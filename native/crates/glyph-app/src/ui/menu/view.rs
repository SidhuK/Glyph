use std::{cell::Cell, rc::Rc, time::Instant};

use gpui::{
    AppContext as _, Bounds, Context, Entity, FocusHandle, Focusable, FontWeight, IntoElement,
    KeyDownEvent, Keystroke, Pixels, Render, Role, ScrollHandle, Subscription, Window, canvas,
    deferred, div, prelude::*, px,
};
use gpui_base::{Align, Placement, Positioner};

use super::{
    item::{Menu, MenuEntry, MenuItem},
    row,
    typed::Typed,
};
use crate::ui::FloatingSurface;

pub(super) const MIN_WIDTH: f32 = 180.;
const MAX_WIDTH: f32 = 320.;
const EDGE_MARGIN: f32 = 8.;
const SUBMENU_PRIORITY: usize = 3;

pub(super) type DismissHandler = Rc<dyn Fn(&mut Window, &mut gpui::App)>;

#[derive(Clone, Copy)]
pub(super) enum MenuStart {
    Unlit,
    Checked,
    CheckedOrFirst,
}

fn typed_letter(keystroke: &Keystroke) -> Option<&str> {
    let held = keystroke.modifiers;
    let letter = keystroke.key_char.as_deref().unwrap_or(&keystroke.key);
    let is_command = held.control || held.platform || held.alt || held.function;
    (!is_command && letter.chars().count() == 1).then_some(letter)
}

struct Submenu {
    index: usize,
    view: Entity<MenuView>,
}

pub struct MenuView {
    menu: Menu,
    highlighted: Option<usize>,
    typed: Typed,
    submenu: Option<Submenu>,
    min_width: Pixels,
    focus: FocusHandle,
    scroll: ScrollHandle,
    row_bounds: Rc<Cell<Bounds<Pixels>>>,
    dismiss: DismissHandler,
    parent: Option<FocusHandle>,
    _live: Option<Subscription>,
}

impl Focusable for MenuView {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl MenuView {
    pub(super) fn new(mut menu: Menu, dismiss: DismissHandler, cx: &mut Context<Self>) -> Self {
        let live = menu.live.as_ref().map(|live| (live.watch)(cx));
        if let Some(live) = menu.live.clone() {
            menu.entries = (live.build)(cx).entries;
            cx.defer(move |cx| (live.opened)(cx));
        }
        Self {
            menu,
            highlighted: None,
            typed: Typed::default(),
            submenu: None,
            min_width: px(MIN_WIDTH),
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            row_bounds: Rc::default(),
            dismiss,
            parent: None,
            _live: live,
        }
    }

    pub(super) fn rebuild(&mut self, cx: &mut Context<Self>) {
        if let Some(live) = &self.menu.live {
            self.menu.entries = (live.build)(cx).entries;
            let count = self.menu.entries.len();
            self.highlighted = self.highlighted.filter(|index| *index < count);
            cx.notify();
        }
    }

    pub(super) fn starting_at(mut self, start: MenuStart) -> Self {
        self.highlighted = match start {
            MenuStart::Unlit => None,
            MenuStart::Checked => self.menu.checked(),
            MenuStart::CheckedOrFirst => self.menu.checked().or_else(|| self.menu.step(None, true)),
        };
        self
    }

    pub(super) fn min_width(mut self, width: Pixels) -> Self {
        self.min_width = width;
        self
    }

    fn highlight(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        if self.highlighted == index {
            return;
        }
        self.highlighted = index;
        if self.submenu.as_ref().map(|submenu| submenu.index) != index {
            self.submenu = None;
        }
        cx.notify();
    }

    fn hover(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu.selectable(index).is_none() {
            return self.highlight(None, cx);
        }
        self.highlight(Some(index), cx);
        self.open_submenu(index, false, window, cx);
    }

    fn open_submenu(
        &mut self,
        index: usize,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(menu) = self
            .menu
            .selectable(index)
            .and_then(|item| item.submenu.clone())
        else {
            return;
        };
        let open = self
            .submenu
            .as_ref()
            .filter(|submenu| submenu.index == index);
        let view = open.map(|submenu| submenu.view.clone()).unwrap_or_else(|| {
            let (dismiss, parent) = (self.dismiss.clone(), self.focus.clone());
            cx.new(|cx| {
                let mut view = Self::new(menu, dismiss, cx);
                view.parent = Some(parent);
                view
            })
        });
        if focus {
            let first = view.read(cx).menu.step(None, true);
            view.update(cx, |view, cx| view.highlight(first, cx));
            view.read(cx).focus.clone().focus(window, cx);
        }
        self.submenu = Some(Submenu { index, view });
        cx.notify();
    }

    fn activate(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.menu.selectable(index).cloned() else {
            return;
        };
        if item.submenu.is_some() {
            return self.open_submenu(index, true, window, cx);
        }
        if item.stays_open {
            if let Some(select) = item.on_select {
                window.defer(cx, move |window, cx| select(window, cx));
            }
            return;
        }
        let dismiss = self.dismiss.clone();
        window.defer(cx, move |window, cx| {
            dismiss(window, cx);
            if let Some(select) = item.on_select {
                window.defer(cx, move |window, cx| select(window, cx));
            }
        });
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let now = Instant::now();
        match (key, self.highlighted) {
            ("space", _) if self.typed.is_going_on(now) => self.find_typed(" ", now, cx),
            ("down", from) => self.move_to(self.menu.step(from, true), cx),
            ("up", from) => self.move_to(self.menu.step(from, false), cx),
            ("home", _) => self.move_to(self.menu.step(None, true), cx),
            ("end", _) => self.move_to(self.menu.step(None, false), cx),
            ("enter" | "space", Some(index)) => self.activate(index, window, cx),
            ("right", Some(index)) => self.open_submenu(index, true, window, cx),
            ("left", _) => self.return_to_parent(window, cx),
            ("escape" | "tab", _) => (self.dismiss.clone())(window, cx),
            _ => match typed_letter(&event.keystroke) {
                Some(letter) => self.find_typed(letter, now, cx),
                None => return,
            },
        }
        cx.stop_propagation();
    }

    fn find_typed(&mut self, letter: &str, now: Instant, cx: &mut Context<Self>) {
        self.typed.push(letter, now);
        let found = self.typed.find(self.menu.labels(), self.highlighted);
        self.move_to(found, cx);
    }

    fn move_to(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        let Some(index) = index else {
            return;
        };
        self.highlight(Some(index), cx);
        self.scroll.scroll_to_item(index);
    }

    fn return_to_parent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(parent) = &self.parent {
            parent.focus(window, cx);
        }
    }

    fn render_item(
        &self,
        index: usize,
        item: &MenuItem,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let highlighted = self.highlighted == Some(index);
        let bounds = self.row_bounds.clone();
        row::menu_row(index, item, highlighted, self.menu.has_quiet_icons, cx)
            .when(highlighted, |row| {
                row.child(
                    canvas(move |area, _, _| bounds.set(area), |_, _, _, _| {})
                        .absolute()
                        .inset_0(),
                )
            })
            .on_mouse_move(cx.listener(move |menu, _, window, cx| menu.hover(index, window, cx)))
            .on_click(cx.listener(move |menu, _, window, cx| menu.activate(index, window, cx)))
            .into_any_element()
    }
}

impl Render for MenuView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entries = self.menu.entries.clone();
        let rows = entries
            .iter()
            .enumerate()
            .map(|(index, entry)| match entry {
                MenuEntry::Item(item) => self.render_item(index, item, cx),
                MenuEntry::Label(label) => row::menu_label(label.clone(), index == 0, cx),
                MenuEntry::Separator => row::menu_separator(cx).into_any_element(),
            });
        let rows: Vec<_> = rows.collect();
        let submenu = self.submenu.as_ref().map(|submenu| submenu.view.clone());
        let max_height = window.viewport_size().height - px(EDGE_MARGIN * 2.);
        div()
            .id("menu")
            .role(Role::Menu)
            .font_weight(FontWeight::NORMAL)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key_down))
            .child(
                FloatingSurface::new().child(
                    div()
                        .id("menu-rows")
                        .flex()
                        .flex_col()
                        .min_w(self.min_width)
                        .max_w(self.min_width.max(px(MAX_WIDTH)))
                        .max_h(max_height)
                        .p(px(4.))
                        .overflow_y_scroll()
                        .track_scroll(&self.scroll)
                        .children(rows),
                ),
            )
            .children(submenu.map(|view| {
                deferred(
                    Positioner::side(self.row_bounds.get())
                        .placement(Placement::Right)
                        .align(Align::Start)
                        .offset(px(4.))
                        .margin(px(EDGE_MARGIN))
                        .child(view),
                )
                .with_priority(SUBMENU_PRIORITY)
            }))
    }
}

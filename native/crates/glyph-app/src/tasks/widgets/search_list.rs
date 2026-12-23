use std::rc::Rc;

use gpui::{
    App, AppContext as _, Context, Entity, EventEmitter, IntoElement, Keystroke, MouseButton,
    Render, Role, ScrollHandle, SharedString, Subscription, Window, div, prelude::*, px,
};

use crate::{
    assets::IconName,
    theme::ActiveTheme as _,
    ui::{
        FloatingSurface, Glyph, Icon, InputEvent, InputState, Named as _, bare_input, input_keys,
        menu_row_frame, menu_separator, menu_trailing,
    },
};

const WIDTH: f32 = 260.;
const HEIGHT: f32 = 280.;

pub struct SearchItem {
    pub id: String,
    pub label: SharedString,
    pub detail: Option<SharedString>,
    pub icon: Option<IconName>,
    pub is_selected: bool,
}

pub struct SearchListEvent(pub String);

type Source = Rc<dyn Fn(&str, &App) -> Vec<SearchItem>>;
type EmptyText = Rc<dyn Fn(&App) -> SharedString>;

pub struct SearchList {
    query: Entity<InputState>,
    source: Source,
    empty: EmptyText,
    width: f32,
    active: usize,
    scroll: ScrollHandle,
    _changes: [Subscription; 3],
}

impl EventEmitter<SearchListEvent> for SearchList {}

impl SearchList {
    pub fn new<S: 'static>(
        source_of: &Entity<S>,
        placeholder: SharedString,
        source: impl Fn(&str, &App) -> Vec<SearchItem> + 'static,
        empty: impl Fn(&App) -> SharedString + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let query = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let changes = [
            cx.observe(source_of, |_, _, cx| cx.notify()),
            cx.subscribe(&query, |list, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    list.active = 0;
                    list.scroll.set_offset(Default::default());
                    cx.notify();
                }
            }),
            input_keys(&query, window, cx, Self::pressed),
        ];
        let focused = query.clone();
        cx.on_next_frame(window, move |_, window, cx| {
            focused.update(cx, |query, cx| query.focus(window, cx));
        });
        Self {
            query,
            source: Rc::new(source),
            empty: Rc::new(empty),
            width: WIDTH,
            active: 0,
            scroll: ScrollHandle::new(),
            _changes: changes,
        }
    }

    pub fn wide(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    fn items(&self, cx: &App) -> Vec<SearchItem> {
        (self.source)(&self.query.read(cx).value(), cx)
    }

    fn pressed(&mut self, key: &Keystroke, _: &mut Window, cx: &mut Context<Self>) -> bool {
        let items = self.items(cx);
        let count = items.len();
        if count == 0 {
            return false;
        }
        let active = self.active.min(count - 1);
        match key.key.as_str() {
            "down" => self.active = (active + 1) % count,
            "up" => self.active = (active + count - 1) % count,
            "enter" => cx.emit(SearchListEvent(items[active].id.clone())),
            _ => return false,
        }
        self.scroll.scroll_to_item(self.active);
        cx.notify();
        true
    }

    fn render_item(
        &self,
        index: usize,
        item: SearchItem,
        is_active: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let (ink, icon_size) = (theme.colors.text_tertiary, theme.scale.icon.sm);
        let check = item.is_selected.then(|| {
            div()
                .flex_none()
                .ml_auto()
                .child(Icon::new(IconName::Tick02Icon).color(theme.colors.text_primary))
        });
        let id = item.id;
        menu_row_frame(is_active, cx)
            .id(index)
            .named(Role::ListBoxOption, item.label.clone())
            .when(is_active, |row| row.aria_active_descendant())
            .children(
                item.icon
                    .map(|icon| Glyph::from(Icon::new(icon).color(ink)).size(icon_size)),
            )
            .child(div().min_w_0().truncate().child(item.label))
            .children(item.detail.map(|detail| {
                menu_trailing(detail, cx)
                    .flex_shrink_1()
                    .min_w_0()
                    .max_w(gpui::relative(0.45))
                    .truncate()
            }))
            .children(check)
            .on_mouse_move(cx.listener(move |list, _, _, cx| {
                if list.active != index {
                    list.active = index;
                    cx.notify();
                }
            }))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(SearchListEvent(id.clone()))))
    }
}

impl Render for SearchList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = self.items(cx);
        let active = self.active.min(items.len().saturating_sub(1));
        let empty = items.is_empty().then(|| (self.empty)(cx));
        let rows: Vec<_> = items
            .into_iter()
            .enumerate()
            .map(|(index, item)| self.render_item(index, item, index == active, cx))
            .collect();
        let theme = cx.theme();
        FloatingSurface::new()
            .w(px(self.width + 8.))
            .p(px(4.))
            .gap(px(2.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(28.))
                    .line_height(px(28.))
                    .px(px(8.))
                    .child(bare_input(&self.query).text_size(theme.scale.text.sm)),
            )
            .child(menu_separator(cx).mx(px(4.)))
            .child(
                div()
                    .id("search-options")
                    .flex()
                    .flex_col()
                    .max_h(px(HEIGHT))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .children(rows)
                    .children(empty.map(|empty| {
                        div()
                            .py(px(6.))
                            .px(px(8.))
                            .text_color(theme.colors.text_tertiary)
                            .child(empty)
                    })),
            )
    }
}

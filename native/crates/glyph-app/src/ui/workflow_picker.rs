use std::{collections::BTreeMap, rc::Rc};

use glyph_core::note_properties::workflow::{PRIORITY, STATUS, WorkflowChoice, WorkflowSet};
use gpui::{
    AnyElement, App, Context, ElementId, FocusHandle, IntoElement, KeyDownEvent, MouseMoveEvent,
    Render, RenderOnce, Role, SharedString, Window, div, prelude::*, px,
};
use gpui_base::Selectable;

use super::{
    ColorRibbon, FloatingSurface, Icon, Named as _, PriorityValue, StatusValue,
    menu::menu_row_frame, popover,
};
use crate::{
    assets::IconName,
    theme::{ActiveTheme as _, TextColor},
};

const LEAST_WIDTH: f32 = 188.;
const OFFSET: f32 = 6.;
const RIBBON_GAP: f32 = 7.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkflowKind {
    Status,
    Priority,
}

impl WorkflowKind {
    pub fn from_id(kind: &str) -> Option<Self> {
        match kind {
            "status" => Some(Self::Status),
            "priority" => Some(Self::Priority),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Status => "status",
            Self::Priority => "priority",
        }
    }

    pub fn set(self) -> &'static WorkflowSet {
        match self {
            Self::Status => &STATUS,
            Self::Priority => &PRIORITY,
        }
    }
}

pub type StatusColors = Rc<BTreeMap<String, String>>;

pub fn status_color(value: &str, colors: &BTreeMap<String, String>) -> Option<TextColor> {
    TextColor::from_id(colors.get(&STATUS.key(value)?)?)
}

type OptionValues = Rc<dyn Fn(&App) -> Vec<String>>;
type ChangeHandler = Rc<dyn Fn(String, &mut Window, &mut App)>;
type ColorHandler = Rc<dyn Fn(String, Option<TextColor>, &mut Window, &mut App)>;
type DismissHandler = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct WorkflowPicker<T: Selectable + IntoElement + 'static> {
    id: ElementId,
    trigger: T,
    kind: WorkflowKind,
    value: SharedString,
    colors: StatusColors,
    options: OptionValues,
    on_change: ChangeHandler,
    on_color: Option<ColorHandler>,
}

impl<T: Selectable + IntoElement + 'static> WorkflowPicker<T> {
    pub fn new(
        id: impl Into<ElementId>,
        kind: WorkflowKind,
        value: impl Into<SharedString>,
        trigger: T,
        on_change: impl Fn(String, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            trigger,
            kind,
            value: value.into(),
            colors: Rc::default(),
            options: Rc::new(|_| Vec::new()),
            on_change: Rc::new(on_change),
            on_color: None,
        }
    }

    pub fn options(mut self, options: impl Fn(&App) -> Vec<String> + 'static) -> Self {
        self.options = Rc::new(options);
        self
    }

    pub fn colors(
        mut self,
        colors: StatusColors,
        on_color: impl Fn(String, Option<TextColor>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.colors = colors;
        self.on_color = Some(Rc::new(on_color));
        self
    }
}

struct PickerMenu {
    kind: WorkflowKind,
    selected: Option<String>,
    choices: Vec<WorkflowChoice>,
    colors: StatusColors,
    active: Option<usize>,
    focus: FocusHandle,
    on_change: ChangeHandler,
    on_color: Option<ColorHandler>,
    dismiss: DismissHandler,
}

impl PickerMenu {
    fn take(&self, index: usize, window: &mut Window, cx: &mut App) {
        let Some(choice) = self.choices.get(index) else {
            return;
        };
        (self.dismiss)(window, cx);
        (self.on_change)(choice.label.clone(), window, cx);
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.choices.len();
        match event.keystroke.key.as_str() {
            "down" => self.active = Some(self.active.map_or(0, |active| (active + 1) % count)),
            "up" => {
                self.active = Some((self.active.unwrap_or_default() + count - 1) % count);
            }
            "enter" | "space" => {
                if let Some(active) = self.active {
                    self.take(active, window, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn render_value(&self, label: &str) -> AnyElement {
        let label = label.to_owned();
        match self.kind {
            WorkflowKind::Status => {
                let color = status_color(&label, &self.colors);
                StatusValue::new(label).color(color).into_any_element()
            }
            WorkflowKind::Priority => PriorityValue::new(label).into_any_element(),
        }
    }

    fn render_ribbon(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let (on_color, status) = (self.on_color.clone()?, self.selected.clone()?);
        let ribbon = ColorRibbon::new(move |color, window, cx| {
            on_color(status.clone(), color, window, cx);
        });
        let ribbon = ribbon.gap(RIBBON_GAP);
        Some(
            div()
                .mt(px(4.))
                .pt(px(6.))
                .px(px(3.))
                .pb(px(1.))
                .border_t_1()
                .border_color(cx.theme().colors.border_light)
                .child(ribbon),
        )
    }
}

impl Render for PickerMenu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let check = cx.theme().scale.icon.sm;
        let rows = self.choices.iter().enumerate().map(|(index, choice)| {
            let is_lit = self.active == Some(index);
            let is_selected = self.selected.as_ref() == Some(&choice.id);
            menu_row_frame(is_lit, cx)
                .id(index)
                .named(Role::MenuItemRadio, choice.label.clone())
                .switched(is_selected)
                .when(is_lit, |row| row.aria_active_descendant())
                .pl(px(4.))
                .child(self.render_value(&choice.label))
                .when(is_selected, |row| {
                    let check = Icon::new(IconName::Tick02Icon).size(check);
                    row.child(div().ml_auto().child(check))
                })
                .on_mouse_move(cx.listener(move |menu, _: &MouseMoveEvent, _, cx| {
                    if menu.active != Some(index) {
                        menu.active = Some(index);
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |menu, _, window, cx| menu.take(index, window, cx)))
        });
        let rows: Vec<_> = rows.collect();
        FloatingSurface::new()
            .p(px(4.))
            .min_w(px(LEAST_WIDTH))
            .child(
                div()
                    .id("choices")
                    .role(Role::Menu)
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .track_focus(&self.focus)
                    .on_key_down(cx.listener(Self::on_key))
                    .children(rows),
            )
            .children(self.render_ribbon(cx))
    }
}

impl<T: Selectable + IntoElement + 'static> RenderOnce for WorkflowPicker<T> {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self {
            id,
            trigger,
            kind,
            value,
            colors,
            options,
            on_change,
            on_color,
        } = self;
        popover(id)
            .offset(px(OFFSET))
            .trigger(trigger)
            .content(move |_, window, cx| {
                let popover = cx.entity().downgrade();
                let held = colors.clone();
                let menu = window.use_keyed_state("workflow-menu", cx, |window, cx| {
                    let options = options(cx);
                    let values = options.iter().map(String::as_str);
                    let choices = kind
                        .set()
                        .choices([value.as_ref()].into_iter().chain(values));
                    let selected = kind.set().key(&value);
                    let active = window.last_input_was_keyboard().then(|| {
                        choices
                            .iter()
                            .position(|choice| Some(&choice.id) == selected.as_ref())
                            .unwrap_or_default()
                    });
                    cx.on_next_frame(window, |menu: &mut PickerMenu, window, cx| {
                        menu.focus.focus(window, cx);
                    });
                    PickerMenu {
                        kind,
                        selected,
                        choices,
                        colors: held,
                        active,
                        focus: cx.focus_handle(),
                        on_change,
                        on_color,
                        dismiss: Rc::new(move |window, cx| {
                            if let Some(popover) = popover.upgrade() {
                                popover.update(cx, |popover, cx| popover.dismiss(window, cx));
                            }
                        }),
                    }
                });
                menu.update(cx, |menu, _| menu.colors = colors);
                menu
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picked_status_colours_follow_aliases() {
        let colors = BTreeMap::from([("in_progress".to_owned(), "red".to_owned())]);
        assert_eq!(status_color("Doing", &colors), Some(TextColor::Red));
        assert_eq!(status_color("Done", &colors), None);
    }
}

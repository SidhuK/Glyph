use std::rc::Rc;

use glyph_core::note_properties::workflow::{PRIORITY, STATUS, WorkflowSet};
use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable, KeyDownEvent, MouseMoveEvent, Render,
    Window, div, prelude::*, px,
};

use super::{panel::PropertiesPanel, row::ROW, trigger::Trigger};
use crate::{
    assets::IconName,
    t,
    theme::{ActiveTheme as _, TextColor, color::fade},
    ui::{
        FloatingSurface, FocusRing as _, Hinted as _, Icon, PriorityValue, StatusValue,
        menu_row_frame, popover,
    },
};

const LEAST_WIDTH: f32 = 188.;
const OFFSET: f32 = 6.;

#[derive(Clone)]
struct Picker {
    panel: Entity<PropertiesPanel>,
    row: usize,
    status: bool,
    value: String,
}

impl Picker {
    fn set(&self) -> &'static WorkflowSet {
        if self.status { &STATUS } else { &PRIORITY }
    }

    fn shown(&self, value: &str, cx: &App) -> AnyElement {
        if self.status {
            let color = self.panel.read(cx).status_color(value);
            return StatusValue::new(value.to_owned())
                .color(color)
                .into_any_element();
        }
        PriorityValue::new(value.to_owned()).into_any_element()
    }

    fn choose(&self, label: String, window: &mut Window, cx: &mut App) {
        let row = self.row;
        self.panel.update(cx, |panel, cx| {
            let set = |property: &mut glyph_core::api::NoteProperty| {
                property.value_text = Some(label);
            };
            panel.change(row, set, window, cx);
        });
    }

    fn paint(&self, color: Option<TextColor>, window: &mut Window, cx: &mut App) {
        if let Some(status) = STATUS.key(&self.value) {
            self.panel.update(cx, |panel, cx| {
                panel.paint_status(status, color, window, cx);
            });
        }
    }

    fn swatches(&self, cx: &App) -> impl IntoElement + use<> {
        let theme = cx.theme().clone();
        let edge = fade(theme.colors.border_default, 72.);
        let round = move |id: &'static str| {
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_center()
                .size(px(18.))
                .rounded_full()
                .border_1()
                .border_color(edge)
                .cursor_pointer()
        };
        let colors = TextColor::ALL.map(|color| {
            let picker = self.clone();
            round(color.id())
                .bg(color.resolve(&theme))
                .hinted(color.label())
                .on_click(move |_, window, cx| picker.paint(Some(color), window, cx))
        });
        let picker = self.clone();
        let clear = round("clear-color")
            .child(
                Icon::new(IconName::MinusSignIcon)
                    .size(px(11.))
                    .color(theme.colors.text_primary)
                    .turn(0.875),
            )
            .hinted(t!("editor:properties.clearColor"))
            .on_click(move |_, window, cx| picker.paint(None, window, cx));
        div()
            .flex()
            .items_center()
            .gap(px(7.))
            .px(px(3.))
            .pt(px(10.))
            .pb(px(1.))
            .children(colors)
            .child(clear)
    }
}

type Dismiss = Rc<dyn Fn(&mut Window, &mut App)>;

struct PickerMenu {
    picker: Picker,
    active: usize,
    focus: FocusHandle,
    dismiss: Dismiss,
}

impl Focusable for PickerMenu {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl PickerMenu {
    fn take(&self, label: String, window: &mut Window, cx: &mut App) {
        self.picker.choose(label, window, cx);
        (self.dismiss)(window, cx);
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let choices = self.picker.set().choices([self.picker.value.as_str()]);
        match event.keystroke.key.as_str() {
            "down" => self.active = (self.active + 1) % choices.len(),
            "up" => self.active = (self.active + choices.len() - 1) % choices.len(),
            "enter" => {
                if let Some(choice) = choices.into_iter().nth(self.active) {
                    self.take(choice.label, window, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for PickerMenu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let picker = self.picker.clone();
        let theme = cx.theme().clone();
        let selected = picker.set().key(&picker.value);
        let choices = picker.set().choices([picker.value.as_str()]);
        let rows = choices.into_iter().enumerate().map(|(index, choice)| {
            let label = choice.label.clone();
            menu_row_frame(index == self.active, cx)
                .id(("workflow-choice", index))
                .pl(px(4.))
                .child(picker.shown(&choice.label, cx))
                .when(selected.as_deref() == Some(choice.id.as_str()), |row| {
                    row.child(
                        div()
                            .ml_auto()
                            .child(Icon::new(IconName::Tick02Icon).size(theme.scale.icon.sm)),
                    )
                })
                .on_mouse_move(cx.listener(move |menu, _: &MouseMoveEvent, _, cx| {
                    if menu.active != index {
                        menu.active = index;
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |menu, _, window, cx| {
                    menu.take(label.clone(), window, cx);
                }))
        });
        let rows: Vec<_> = rows.collect();
        let swatches = (picker.status && selected.is_some()).then(|| {
            div()
                .mt(px(4.))
                .border_t_1()
                .border_color(theme.colors.border_light)
                .child(picker.swatches(cx))
        });
        FloatingSurface::new()
            .p(px(4.))
            .min_w(px(LEAST_WIDTH))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .track_focus(&self.focus)
                    .on_key_down(cx.listener(Self::key))
                    .children(rows),
            )
            .children(swatches)
    }
}

impl PropertiesPanel {
    pub(super) fn workflow_cell(&self, id: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let property = &self.row(id)?.property;
        let picker = Picker {
            panel: cx.entity(),
            row: id,
            status: property.kind == "status",
            value: property.value_text.clone().unwrap_or_default(),
        };
        let shown = match (picker.value.trim(), picker.status) {
            ("", true) => "not_started",
            ("", false) => "no",
            (value, _) => value,
        };
        let color = picker.status.then(|| self.status_color(shown)).flatten();
        let face = match picker.status {
            true => StatusValue::new(shown.to_owned())
                .quiet()
                .color(color)
                .into_any_element(),
            false => PriorityValue::new(shown.to_owned())
                .quiet()
                .into_any_element(),
        };
        let face = div()
            .id(("property-workflow", id))
            .flex()
            .items_center()
            .h(px(ROW))
            .cursor_pointer()
            .tab_index(0)
            .inner_focus_ring(cx)
            .child(face);
        let cell = popover(("property-workflow-picker", id))
            .offset(px(OFFSET))
            .trigger(Trigger::new(face))
            .content(move |_, window, cx| {
                let popover = cx.entity().downgrade();
                let picker = picker.clone();
                window.use_keyed_state("workflow-menu", cx, |window, cx| {
                    let value = picker.value.clone();
                    let key = picker.set().key(&value);
                    let choices = picker.set().choices([value.as_str()]);
                    let place = choices
                        .iter()
                        .position(|held| Some(&held.id) == key.as_ref());
                    cx.on_next_frame(window, |menu: &mut PickerMenu, window, cx| {
                        menu.focus.focus(window, cx);
                    });
                    PickerMenu {
                        picker,
                        active: place.unwrap_or(0),
                        focus: cx.focus_handle(),
                        dismiss: Rc::new(move |window, cx| {
                            popover
                                .update(cx, |popover, cx| popover.dismiss(window, cx))
                                .ok();
                        }),
                    }
                })
            });
        Some(cell.into_any_element())
    }

    pub(super) fn status_color(&self, value: &str) -> Option<TextColor> {
        let color = self.status_colors.get(&STATUS.key(value)?)?;
        TextColor::from_id(color)
    }
}

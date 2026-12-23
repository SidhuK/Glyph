use std::{cell::RefCell, collections::HashMap, rc::Rc};

use gpui::{
    AnyElement, App, Bounds, ElementId, IntoElement, Pixels, RenderOnce, Role, SharedString,
    Window, canvas, div, prelude::*, px,
};

use super::{Label, ROW_INSET, help_text};
use crate::{
    theme::{ActiveTheme as _, color::fade},
    ui::{Named as _, RevealsFocus as _, Switch},
};

pub(in crate::settings) const ROW_GROUP: &str = "settings-row";
const COPY_WIDTH: f32 = 280.;
const PERIOD_LABEL_WIDTH: f32 = 128.;
const PERIOD_HEIGHT: f32 = 40.;

type ToggleHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type Positions = Rc<RefCell<HashMap<&'static str, Bounds<Pixels>>>>;

#[derive(Clone, Default)]
pub(in crate::settings) struct RowPlace {
    pub ids: Vec<&'static str>,
    pub positions: Positions,
    pub is_target: bool,
}

impl RowPlace {
    pub fn marker(&self) -> impl IntoElement + use<> {
        let (ids, positions) = (self.ids.clone(), self.positions.clone());
        canvas(
            move |area, _, _| {
                let mut positions = positions.borrow_mut();
                positions.extend(ids.iter().map(|id| (*id, area)));
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    pub fn outline(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let theme = cx.theme();
        self.is_target.then(|| {
            div()
                .absolute()
                .inset_0()
                .rounded(theme.radius.md)
                .border_2()
                .border_color(fade(theme.colors.interactive_accent, 36.))
        })
    }
}

struct Toggle {
    checked: bool,
    disabled: bool,
    on_change: ToggleHandler,
}

#[derive(IntoElement)]
pub(in crate::settings) struct SettingsRow {
    id: ElementId,
    label: Label,
    spoken: Option<SharedString>,
    beside_label: Option<AnyElement>,
    help: Option<AnyElement>,
    control: Vec<AnyElement>,
    toggle: Option<Toggle>,
    place: RowPlace,
    is_full_width: bool,
    is_period: bool,
    is_nested: bool,
    is_last: bool,
}

impl SettingsRow {
    pub fn new(id: impl Into<ElementId>, label: Label) -> Self {
        Self {
            id: id.into(),
            label,
            spoken: None,
            beside_label: None,
            help: None,
            control: Vec::new(),
            toggle: None,
            place: RowPlace::default(),
            is_full_width: false,
            is_period: false,
            is_nested: false,
            is_last: false,
        }
    }

    pub fn placed(mut self, place: RowPlace) -> Self {
        self.place = place;
        self
    }

    pub fn spoken(mut self, name: SharedString) -> Self {
        self.spoken = Some(name);
        self
    }

    pub fn beside_label(mut self, element: impl IntoElement) -> Self {
        self.beside_label = Some(element.into_any_element());
        self
    }

    pub fn help(mut self, help: impl IntoElement) -> Self {
        self.help = Some(help.into_any_element());
        self
    }

    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.control = vec![control.into_any_element()];
        self
    }

    pub fn also(mut self, control: impl IntoElement) -> Self {
        self.control.push(control.into_any_element());
        self
    }

    pub fn toggle(
        mut self,
        checked: bool,
        on_change: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.toggle = Some(Toggle {
            checked,
            disabled: false,
            on_change: Rc::new(on_change),
        });
        self
    }

    pub fn toggle_disabled(mut self, disabled: bool) -> Self {
        if let Some(toggle) = &mut self.toggle {
            toggle.disabled = disabled;
        }
        self
    }

    pub fn full_width(mut self) -> Self {
        self.is_full_width = true;
        self
    }

    pub fn period(mut self) -> Self {
        self.is_period = true;
        self
    }

    pub fn nested(mut self) -> Self {
        self.is_nested = true;
        self.last()
    }

    pub(super) fn last(mut self) -> Self {
        self.is_last = true;
        self
    }

    fn copy(
        label: Label,
        beside: Option<AnyElement>,
        help: Option<AnyElement>,
        cx: &App,
    ) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .flex_basis(px(COPY_WIDTH))
            .min_w_0()
            .gap(px(2.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(label)
                    .children(beside),
            )
            .children(help.map(|help| help_text(help, cx)))
    }

    fn period_copy(label: Label, help: Option<AnyElement>, cx: &App) -> gpui::Div {
        div()
            .flex()
            .flex_1()
            .items_center()
            .gap(px(12.))
            .min_w_0()
            .child(div().flex_none().min_w(px(PERIOD_LABEL_WIDTH)).child(label))
            .children(help.map(|help| help_text(help, cx).min_w_0().truncate()))
    }
}

impl RenderOnce for SettingsRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let has_help = self.help.is_some();
        let name = self.spoken.unwrap_or_else(|| self.label.text());
        let copy = if self.is_period {
            Self::period_copy(self.label, self.help, cx)
        } else {
            Self::copy(self.label, self.beside_label, self.help, cx)
        };
        let copy = copy.when(self.is_full_width, |copy| copy.w_full().flex_none());
        let (outline, marker) = (self.place.outline(cx), self.place.marker());
        let colors = cx.theme().colors;
        let flip = self.toggle.as_ref().filter(|toggle| !toggle.disabled);
        let flip = flip.map(|toggle| (toggle.checked, toggle.on_change.clone()));
        let switch = self.toggle.map(|toggle| {
            let on_change = toggle.on_change;
            Switch::new("switch", toggle.checked, move |checked, window, cx| {
                cx.stop_propagation();
                on_change(checked, window, cx);
            })
            .slim()
            .name(name.clone())
            .disabled(toggle.disabled)
        });
        let control = div()
            .flex()
            .min_w_0()
            .max_w_full()
            .ml_auto()
            .items_center()
            .justify_end()
            .gap(px(12.))
            .when(self.is_full_width, |control| control.w_full())
            .children(self.control)
            .children(switch);
        div()
            .id(self.id.clone())
            .group(ROW_GROUP)
            .named(Role::Group, name)
            .reveals_focus(self.id, window, cx)
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap_x(px(24.))
            .gap_y(px(8.))
            .min_h(px(44.))
            .px(px(ROW_INSET))
            .py(px(if has_help { 10. } else { 8. }))
            .map(|row| {
                if self.is_period {
                    row.h(px(PERIOD_HEIGHT)).min_h(px(PERIOD_HEIGHT)).py_0()
                } else {
                    row.flex_wrap()
                }
            })
            .when(self.is_nested, |row| row.min_h_0().px_0().py(px(8.)))
            .when(self.place.is_target, |row| row.bg(colors.bg_hover))
            .child(marker)
            .child(copy)
            .child(control)
            .children(outline)
            .when(!self.is_last, |row| {
                row.child(
                    div()
                        .absolute()
                        .left(px(ROW_INSET))
                        .right(px(ROW_INSET))
                        .bottom_0()
                        .h(px(1.))
                        .bg(colors.border_light),
                )
            })
            .when_some(flip, |row, (checked, on_change)| {
                row.cursor_pointer()
                    .on_click(move |_, window, cx| on_change(!checked, window, cx))
            })
    }
}

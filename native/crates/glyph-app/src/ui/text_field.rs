use gpui::{
    AnyElement, App, Entity, Focusable as _, IntoElement, RenderOnce, Window, div, prelude::*, px,
    rems,
};
use gpui_component::input::{Input, InputState};

use super::{Icon, IconButton};
use crate::{
    assets::IconName,
    t,
    theme::{ActiveTheme as _, color::fade},
};

const FOCUS_RING_WIDTH: f32 = 3.;
const DISABLED_OPACITY: f32 = 0.5;

pub fn bare_input(state: &Entity<InputState>) -> Input {
    Input::new(state).appearance(false).px_0().py_0().h_full()
}

#[derive(IntoElement)]
pub struct TextField {
    state: Entity<InputState>,
    leading: Option<AnyElement>,
    trailing: Option<AnyElement>,
    invalid: bool,
    disabled: bool,
}

impl TextField {
    pub fn new(state: &Entity<InputState>) -> Self {
        Self {
            state: state.clone(),
            leading: None,
            trailing: None,
            invalid: false,
            disabled: false,
        }
    }

    pub fn leading(mut self, leading: impl IntoElement) -> Self {
        self.leading = Some(leading.into_any_element());
        self
    }

    pub fn trailing(mut self, trailing: impl IntoElement) -> Self {
        self.trailing = Some(trailing.into_any_element());
        self
    }

    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for TextField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let focused = self.state.focus_handle(cx).is_focused(window);
        let border = match (self.invalid, focused) {
            (true, _) => colors.status_danger_fg,
            (false, true) => colors.interactive_accent,
            (false, false) => colors.border_default,
        };
        div()
            .flex()
            .w_full()
            .min_w_0()
            .h(rems(2.25))
            .items_center()
            .gap(px(8.))
            .px(rems(0.75))
            .rounded(theme.radius.md)
            .border_1()
            .border_color(border)
            .relative()
            .when(focused, |field| {
                field.bg(colors.bg_primary).child(
                    div()
                        .absolute()
                        .inset(px(-FOCUS_RING_WIDTH - 1.))
                        .rounded(theme.radius.md + px(FOCUS_RING_WIDTH))
                        .border(px(FOCUS_RING_WIDTH))
                        .border_color(fade(border, 50.)),
                )
            })
            .when(self.disabled, |field| field.opacity(DISABLED_OPACITY))
            .children(self.leading)
            .child(
                bare_input(&self.state)
                    .text_size(theme.scale.text.sm)
                    .disabled(self.disabled),
            )
            .children(self.trailing)
    }
}

#[derive(IntoElement)]
pub struct SearchField {
    state: Entity<InputState>,
}

impl SearchField {
    pub fn new(state: &Entity<InputState>) -> Self {
        Self {
            state: state.clone(),
        }
    }
}

impl RenderOnce for SearchField {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let state = self.state;
        let empty = state.read(cx).value().is_empty();
        div()
            .flex()
            .w_full()
            .min_w_0()
            .h(px(28.))
            .items_center()
            .gap(px(6.))
            .px(px(8.))
            .rounded(theme.radius.md)
            .bg(theme.colors.search_field_bg)
            .child(
                Icon::new(IconName::Search01Icon)
                    .size(theme.scale.icon.sm)
                    .color(theme.colors.text_tertiary),
            )
            .child(bare_input(&state).text_size(theme.scale.text.sm))
            .when(!empty, |field| {
                field.child(
                    IconButton::new("clear-search", IconName::Cancel01Icon)
                        .size(px(18.))
                        .icon_size(theme.scale.icon.xs)
                        .hint(t!("collections.clearSearch"))
                        .on_click(move |_, window, cx| {
                            state.update(cx, |state, cx| {
                                state.set_value("", window, cx);
                                state.focus(window, cx);
                            });
                        }),
                )
            })
    }
}

use gpui::{
    App, Entity, Focusable as _, IntoElement, RenderOnce, Window, div, prelude::*, px, rems,
};
use gpui_component::input::{Input, InputState};

use crate::theme::{ActiveTheme as _, color::fade};

const FOCUS_RING_WIDTH: f32 = 3.;

pub fn bare_input(state: &Entity<InputState>) -> Input {
    Input::new(state).appearance(false).px_0().py_0().h_full()
}

#[derive(IntoElement)]
pub struct TextField {
    state: Entity<InputState>,
    invalid: bool,
}

impl TextField {
    pub fn new(state: &Entity<InputState>) -> Self {
        Self {
            state: state.clone(),
            invalid: false,
        }
    }

    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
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
            .child(bare_input(&self.state).text_size(theme.scale.text.sm))
    }
}

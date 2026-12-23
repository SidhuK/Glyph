use gpui::{App, IntoElement, div, linear_color_stop, linear_gradient, prelude::*, px};

use crate::theme::{ActiveTheme as _, color::fade};

pub(super) const FADE_HEIGHT: f32 = 12.;

pub(super) fn bottom_fade(cx: &App) -> Option<impl IntoElement + use<>> {
    let theme = cx.theme();
    let surface = theme.sidebar_surface();
    (surface.a >= 1.).then(|| {
        div()
            .absolute()
            .bottom_0()
            .left_0()
            .right_0()
            .h(px(FADE_HEIGHT))
            .bg(linear_gradient(
                0.,
                linear_color_stop(surface, 0.),
                linear_color_stop(fade(surface, 0.), 1.),
            ))
    })
}

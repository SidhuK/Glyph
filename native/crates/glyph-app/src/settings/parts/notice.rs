use gpui::{App, SharedString, div, prelude::*, px, relative};

use crate::theme::{
    ActiveTheme as _,
    color::{fade, mix},
};

pub(in crate::settings) fn error_notice(message: impl Into<SharedString>, cx: &App) -> gpui::Div {
    let message: SharedString = message.into();
    let theme = cx.theme();
    let colors = &theme.colors;
    div()
        .py(px(9.))
        .px(px(10.))
        .rounded(theme.radius.md)
        .border_1()
        .border_color(colors.status_danger_border)
        .bg(colors.status_danger_bg)
        .text_color(colors.status_danger_fg)
        .text_size(theme.scale.text.sm)
        .line_height(relative(1.4))
        .child(message)
}

pub(in crate::settings) fn success_notice(message: impl Into<SharedString>, cx: &App) -> gpui::Div {
    let message: SharedString = message.into();
    let theme = cx.theme();
    let green = theme.colors.color_green_500;
    div()
        .py(px(8.))
        .px(px(10.))
        .rounded(theme.radius.md)
        .border_1()
        .border_color(fade(green, 30.))
        .bg(fade(green, 11.))
        .text_color(mix(green, 80., theme.colors.text_primary))
        .text_size(theme.scale.text.xs)
        .text_center()
        .child(message)
}

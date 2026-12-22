use gpui::{App, Div, FontWeight, IntoElement, div, prelude::*, px};

use super::license_card::license_card;
use crate::{theme::ActiveTheme as _, ui::WindowDrag as _};

pub(super) fn sidebar_frame(content: impl IntoElement, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .size_full()
        .child(
            div()
                .id("sidebar-header")
                .drags_window()
                .flex_none()
                .w_full()
                .h(theme.scale.px(48.) - px(6.)),
        )
        .child(content)
        .children(license_card(cx))
}

pub(crate) fn sidebar_without_space(cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let colors = theme.colors;
    let content = div()
        .flex()
        .flex_col()
        .flex_1()
        .gap(px(6.))
        .p(theme.scale.px(12.))
        .child(
            div()
                .text_size(theme.scale.text.base)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colors.text_primary)
                .child("No space open"),
        )
        .child(
            div()
                .text_size(theme.scale.text.sm)
                .text_color(colors.text_tertiary)
                .child("Open or create a space to get started."),
        );
    sidebar_frame(content, cx)
}

use gpui::{Div, FontWeight, IntoElement, Pixels, SharedString, div, prelude::*, px, relative};

use crate::theme::Theme;

pub const COLUMN_GAP: Pixels = px(12.);

pub fn label_column(theme: &Theme) -> Pixels {
    theme.scale.text.base * (104. / 14.)
}

pub fn section_label(theme: &Theme) -> Div {
    div()
        .flex()
        .items_center()
        .min_h(theme.scale.text.base * 2.)
        .text_size(theme.scale.text.xs2)
        .font_weight(FontWeight::SEMIBOLD)
        .line_height(relative(1.2))
        .text_color(theme.colors.text_secondary)
}

pub fn quiet_line(text: SharedString, theme: &Theme) -> impl IntoElement + use<> {
    div()
        .text_size(theme.scale.text.sm)
        .line_height(relative(1.3))
        .text_color(theme.colors.text_tertiary)
        .child(text)
}

use gpui::{FontFeatures, Hsla, px, size, transparent_black};
use markraft_gpui::EditorStyle;
use markraft_syntax::Tone;

use super::metrics::Metrics;
use crate::theme::{
    CodeColors, HighlightColor, TextColor, Theme,
    color::{fade, mix},
};

const MATH_SCALE: f32 = 1.21;

pub fn editor_style(theme: &Theme, metrics: &Metrics) -> EditorStyle {
    let colors = &theme.colors;
    EditorStyle {
        padding: px(0.),
        max_line_width: metrics.column,
        picture_width: px(720.),
        shrink_inline_pictures: false,
        font_family: theme.fonts.editor.clone(),
        body_size: metrics.size,
        heading_sizes: metrics.headings.map(|heading| heading.size),
        line_height_ratio: metrics.line_ratio,
        background: transparent_black(),
        text: colors.editor_body_color,
        muted_text: colors.text_tertiary,
        placeholder: colors.text_placeholder,
        marker: colors.text_tertiary,
        link: colors.interactive_accent,
        broken_link: colors.text_tertiary,
        selection: colors.text_selection,
        selection_inactive: colors.text_selection,
        code_background: transparent_black(),
        inline_code_background: colors.bg_tertiary,
        inline_code_text: colors.text_primary,
        code_radius: theme.radius.sm,
        highlight: colors.highlight_yellow,
        find: fade(colors.interactive_accent, 18.),
        table_header_background: transparent_black(),
        rule: colors.border_light,
        scrollbar: colors.scrollbar_thumb,
        popup_background: colors.floating_surface_bg,
        popup_border: colors.border_light,
        popup_selected: colors.bg_hover,
        popup_hover: colors.bg_hover,
        code_font: theme.fonts.mono.clone(),
        code_features: FontFeatures::disable_ligatures(),
        math_scale: MATH_SCALE,
        math_display: false,
        heading_font: theme.fonts.heading.clone(),
        chrome_font: theme.fonts.ui.clone(),
        inline_code_scale: 0.9,
        caret: colors.interactive_accent,
        link_underline: Some(mix(colors.text_tertiary, 55., colors.bg_primary)),
        text_colors: TextColor::ALL
            .iter()
            .map(|color| (color.id().into(), color.resolve(theme)))
            .collect(),
        highlight_colors: HighlightColor::ALL
            .iter()
            .map(|color| (color.id().into(), color.resolve(theme)))
            .collect(),
        cell_padding: size(px(10.5), px(8.5)),
        fill_tables: true,
        ..EditorStyle::default()
    }
}

pub fn code_color(tone: Tone, theme: &Theme) -> Hsla {
    let code = CodeColors::of(theme);
    match tone {
        Tone::Comment => code.comment,
        Tone::Keyword => code.keyword,
        Tone::String => code.string,
        Tone::Number => code.number,
        Tone::Name => code.title,
        Tone::Type => code.kind,
        Tone::Meta => code.meta,
        Tone::Variable => code.variable,
        Tone::Text => theme.colors.text_primary,
    }
}

pub fn quote_fill(theme: &Theme) -> Hsla {
    mix(theme.colors.bg_secondary, 72., theme.colors.bg_primary)
}

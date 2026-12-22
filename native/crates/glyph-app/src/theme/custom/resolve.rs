use super::CustomColors;
use crate::theme::{
    appearance::Appearance,
    color::{fade, mix, mix_oklab},
    colors::Colors,
};

pub(super) fn resolve(source: &CustomColors, appearance: Appearance, base: Colors) -> Colors {
    let surfaces = with_surfaces(source, appearance, base);
    with_derived(appearance, with_semantics(source, surfaces))
}

fn with_surfaces(source: &CustomColors, appearance: Appearance, base: Colors) -> Colors {
    let CustomColors {
        background,
        foreground,
        border,
        accent,
        ..
    } = *source;
    let selection_opacity = if appearance.is_dark() { 40. } else { 24. };
    Colors {
        bg_primary: background,
        bg_secondary: source.surface,
        bg_sidebar: source.sidebar,
        bg_tertiary: source.elevated,
        bg_canvas: source.canvas,
        bg_hover: fade(foreground, 8.),
        bg_active: fade(foreground, 14.),
        interactive_hover: fade(foreground, 8.),
        text_primary: foreground,
        text_secondary: mix(foreground, 68., background),
        text_tertiary: mix(foreground, 45., background),
        text_placeholder: mix(foreground, 35., background),
        text_inverse: background,
        text_accent: accent,
        border_default: border,
        border_light: fade(border, 55.),
        border_strong: mix(border, 60., foreground),
        border_focus: fade(accent, 45.),
        interactive_accent: accent,
        interactive_accent_hover: source.accent_hover,
        accent_color: accent,
        link_color: source.link,
        text_selection: fade(source.selection, selection_opacity),
        selection_bg_muted: fade(accent, 14.),
        scrollbar_thumb: fade(foreground, 16.),
        scrollbar_thumb_hover: fade(foreground, 28.),
        glass_bg: fade(background, 82.),
        ..base
    }
}

fn with_semantics(source: &CustomColors, base: Colors) -> Colors {
    let CustomColors {
        background,
        success,
        warning,
        info,
        danger,
        palette,
        ..
    } = *source;
    Colors {
        palette_red: palette.red,
        palette_orange: palette.orange,
        palette_yellow: palette.yellow,
        palette_green: palette.green,
        palette_cyan: palette.cyan,
        palette_blue: palette.blue,
        palette_purple: palette.purple,
        palette_gray: palette.gray,
        text_error: danger,
        feedback_error_bg: mix(danger, 14., background),
        status_info_fg: info,
        status_success_fg: success,
        status_success_bg: fade(success, 14.),
        status_warning_fg: warning,
        status_danger_fg: danger,
        status_danger_bg: fade(danger, 12.),
        status_danger_border: fade(danger, 36.),
        callout_info: info,
        callout_tip: success,
        callout_warning: warning,
        callout_error: danger,
        ai_accent_chat: palette.blue,
        ai_accent_create: palette.red,
        text_color_gray: palette.gray,
        text_color_brown: mix_oklab(palette.orange, 58., palette.gray),
        text_color_orange: palette.orange,
        text_color_yellow: palette.yellow,
        text_color_green: palette.green,
        text_color_blue: palette.blue,
        text_color_purple: palette.purple,
        text_color_red: palette.red,
        highlight_yellow: fade(warning, 24.),
        highlight_blue: fade(info, 20.),
        highlight_green: fade(success, 22.),
        highlight_red: fade(danger, 18.),
        ..base
    }
}

fn with_derived(appearance: Appearance, colors: Colors) -> Colors {
    let Colors {
        bg_primary,
        text_primary,
        interactive_accent,
        ..
    } = colors;
    let dark = appearance.is_dark();
    Colors {
        bg_inset: if dark {
            mix(bg_primary, 95., text_primary)
        } else {
            mix(colors.bg_secondary, 86., bg_primary)
        },
        floating_surface_bg: if dark {
            mix(bg_primary, 94., text_primary)
        } else {
            bg_primary
        },
        pill_contrast_fg: if dark {
            mix(text_primary, 94., gpui::white())
        } else {
            colors.pill_contrast_fg
        },
        state_on: colors.bg_active,
        state_selected: fade(interactive_accent, 10.),
        search_field_bg: colors.bg_hover,
        editor_body_color: mix(text_primary, 96., colors.text_secondary),
        text_quaternary: colors.text_placeholder,
        toast_success: colors.status_success_fg,
        toast_error: colors.status_danger_fg,
        toast_warning: colors.status_warning_fg,
        toast_info: colors.status_info_fg,
        toast_action: interactive_accent,
        ..colors
    }
}

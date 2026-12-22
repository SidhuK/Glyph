use gpui::Hsla;

macro_rules! color_tokens {
    ($($field:ident = $token:literal),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Colors {
            $(pub $field: Hsla),*
        }

        impl Colors {
            pub const TOKENS: &'static [&'static str] = &[$($token),*];

            pub fn from_tokens(mut value: impl FnMut(&str) -> Hsla) -> Self {
                Self { $($field: value($token)),* }
            }

            pub fn token(&self, token: &str) -> Option<Hsla> {
                match token {
                    $($token => Some(self.$field),)*
                    _ => None,
                }
            }
        }
    };
}

color_tokens! {
    accent_color = "accent-color",
    ai_accent_chat = "ai-accent-chat",
    ai_accent_create = "ai-accent-create",
    bg_active = "bg-active",
    bg_canvas = "bg-canvas",
    bg_hover = "bg-hover",
    bg_inset = "bg-inset",
    bg_primary = "bg-primary",
    bg_secondary = "bg-secondary",
    bg_sidebar = "bg-sidebar",
    bg_tertiary = "bg-tertiary",
    border_default = "border-default",
    border_focus = "border-focus",
    border_light = "border-light",
    border_strong = "border-strong",
    callout_error = "callout-error",
    callout_info = "callout-info",
    callout_tip = "callout-tip",
    callout_warning = "callout-warning",
    color_blue_300 = "color-blue-300",
    color_blue_500 = "color-blue-500",
    color_blue_600 = "color-blue-600",
    color_gray_100 = "color-gray-100",
    color_gray_50 = "color-gray-50",
    color_gray_800 = "color-gray-800",
    color_gray_900 = "color-gray-900",
    color_green_500 = "color-green-500",
    color_orange_dark_400 = "color-orange-dark-400",
    color_red_500 = "color-red-500",
    color_white = "color-white",
    color_yellow_500 = "color-yellow-500",
    editor_body_color = "editor-body-color",
    feedback_error_bg = "feedback-error-bg",
    floating_surface_bg = "floating-surface-bg",
    glass_bg = "glass-bg",
    text_color_blue = "glyph-inline-color-blue",
    text_color_brown = "glyph-inline-color-brown",
    text_color_gray = "glyph-inline-color-gray",
    text_color_green = "glyph-inline-color-green",
    text_color_orange = "glyph-inline-color-orange",
    text_color_purple = "glyph-inline-color-purple",
    text_color_red = "glyph-inline-color-red",
    text_color_yellow = "glyph-inline-color-yellow",
    highlight_blue = "glyph-inline-highlight-blue",
    highlight_green = "glyph-inline-highlight-green",
    highlight_red = "glyph-inline-highlight-red",
    highlight_yellow = "glyph-inline-highlight-yellow",
    toast_fill = "glyph-toast-fill",
    toast_muted = "glyph-toast-muted",
    toast_text = "glyph-toast-text",
    interactive_accent = "interactive-accent",
    interactive_accent_hover = "interactive-accent-hover",
    interactive_hover = "interactive-hover",
    link_color = "link-color",
    palette_blue = "palette-blue",
    palette_cyan = "palette-cyan",
    palette_gray = "palette-gray",
    palette_green = "palette-green",
    palette_orange = "palette-orange",
    palette_purple = "palette-purple",
    palette_red = "palette-red",
    palette_yellow = "palette-yellow",
    pill_contrast_fg = "pill-contrast-fg",
    scrim = "scrim",
    scrollbar_thumb = "scrollbar-thumb",
    scrollbar_thumb_hover = "scrollbar-thumb-hover",
    search_field_bg = "search-field-bg",
    selection_bg_muted = "selection-bg-muted",
    toast_action = "sileo-state-action",
    toast_error = "sileo-state-error",
    toast_info = "sileo-state-info",
    toast_success = "sileo-state-success",
    toast_warning = "sileo-state-warning",
    state_on = "state-on",
    state_selected = "state-selected",
    status_danger_bg = "status-danger-bg",
    status_danger_border = "status-danger-border",
    status_danger_fg = "status-danger-fg",
    status_info_fg = "status-info-fg",
    status_success_bg = "status-success-bg",
    status_success_fg = "status-success-fg",
    status_warning_fg = "status-warning-fg",
    text_accent = "text-accent",
    text_error = "text-error",
    text_inverse = "text-inverse",
    text_placeholder = "text-placeholder",
    text_primary = "text-primary",
    text_quaternary = "text-quaternary",
    text_secondary = "text-secondary",
    text_selection = "text-selection",
    text_tertiary = "text-tertiary",
}

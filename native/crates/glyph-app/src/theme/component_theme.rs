use gpui::{App, Pixels, SharedString, px};
use gpui_base::Easing;
use gpui_component::theme::{Theme as ComponentTheme, ThemeColor, ThemeMode};

use super::{Theme, color::fade, motion::DIALOG};

pub(super) fn apply(theme: &Theme, cx: &mut App) {
    let mode = if theme.is_dark() {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    if ComponentTheme::global(cx).mode != mode {
        ComponentTheme::change(mode, None, cx);
    }
    let colors = colors(theme, ComponentTheme::global(cx).colors);
    let fonts = &theme.fonts;
    let (ui, mono) = (fonts.ui.clone(), fonts.mono.clone());
    let (rem, mono_size) = (theme.scale.rem, theme.scale.text.sm);
    let radii = (theme.radius.md, theme.radius.lg);
    ComponentTheme::update(cx, move |component| {
        component.colors = colors;
        set_metrics(component, (ui, mono), (rem, mono_size), radii);
    });
}

pub(super) fn with_colors_of<R>(
    theme: &Theme,
    cx: &mut App,
    draw: impl FnOnce(&mut App) -> R,
) -> R {
    let usual = ComponentTheme::global(cx).colors;
    ComponentTheme::global_mut(cx).colors = colors(theme, usual);
    let drawn = draw(cx);
    ComponentTheme::global_mut(cx).colors = usual;
    drawn
}

fn set_metrics(
    component: &mut ComponentTheme,
    (ui, mono): (SharedString, SharedString),
    (rem, mono_size): (Pixels, Pixels),
    (radius, radius_lg): (Pixels, Pixels),
) {
    component.font_family = ui;
    component.mono_font_family = mono;
    component.font_size = rem;
    component.mono_font_size = mono_size;
    component.radius = radius;
    component.radius_lg = radius_lg;
    component.window_radius = px(0.);
    component.shadow = false;
    component.focus_ring = false;
    component.motion.duration_normal = DIALOG;
    component.motion.easing_enter = Easing::Ease;
}

fn colors(theme: &Theme, mut colors: ThemeColor) -> ThemeColor {
    let glyph = &theme.colors;
    let clear = gpui::transparent_black();
    colors.background = glyph.bg_primary;
    colors.foreground = glyph.text_primary;
    colors.muted = glyph.bg_secondary;
    colors.muted_foreground = glyph.text_placeholder;
    colors.border = glyph.border_default;
    colors.input = glyph.border_default;
    colors.ring = glyph.border_focus;
    colors.caret = glyph.text_primary;
    colors.selection = glyph.text_selection;
    colors.accent = glyph.bg_hover;
    colors.accent_foreground = glyph.text_primary;
    colors.popover = glyph.floating_surface_bg;
    colors.popover_foreground = glyph.text_primary;
    colors.overlay = glyph.scrim;
    colors.primary = glyph.interactive_accent;
    colors.primary_hover = glyph.interactive_accent_hover;
    colors.primary_active = glyph.interactive_accent_hover;
    colors.primary_foreground = glyph.text_inverse;
    colors.button_primary = glyph.interactive_accent;
    colors.button_primary_hover = glyph.interactive_accent_hover;
    colors.button_primary_active = glyph.interactive_accent_hover;
    colors.button_primary_foreground = glyph.text_inverse;
    colors.secondary = glyph.bg_secondary;
    colors.secondary_hover = glyph.bg_hover;
    colors.secondary_active = glyph.bg_active;
    colors.secondary_foreground = glyph.text_primary;
    colors.danger = glyph.status_danger_fg;
    colors.danger_hover = fade(glyph.status_danger_fg, 90.);
    colors.danger_active = fade(glyph.status_danger_fg, 80.);
    colors.danger_foreground = glyph.text_inverse;
    colors.success = glyph.status_success_fg;
    colors.warning = glyph.status_warning_fg;
    colors.info = glyph.status_info_fg;
    colors.link = glyph.link_color;
    colors.link_hover = glyph.link_color;
    colors.link_active = glyph.link_color;
    colors.list = glyph.bg_primary;
    colors.list_hover = glyph.bg_hover;
    colors.list_active = glyph.state_selected;
    colors.list_active_border = clear;
    colors.list_even = clear;
    colors.list_head = glyph.bg_inset;
    colors.table = glyph.bg_primary;
    colors.table_hover = glyph.bg_hover;
    colors.table_active = glyph.state_selected;
    colors.table_active_border = clear;
    colors.table_even = clear;
    colors.table_head = glyph.bg_inset;
    colors.table_head_foreground = glyph.text_tertiary;
    colors.table_row_border = glyph.border_light;
    colors.scrollbar = clear;
    colors.scrollbar_thumb = glyph.scrollbar_thumb;
    colors.scrollbar_thumb_hover = glyph.scrollbar_thumb_hover;
    colors.sidebar = glyph.bg_sidebar;
    colors.sidebar_foreground = glyph.text_primary;
    colors.sidebar_border = glyph.border_default;
    colors.sidebar_accent = glyph.state_selected;
    colors.sidebar_accent_foreground = glyph.text_primary;
    colors.switch = glyph.bg_active;
    colors.slider_bar = glyph.bg_active;
    colors.slider_thumb = glyph.interactive_accent;
    colors.progress_bar = glyph.interactive_accent;
    colors.skeleton = glyph.bg_hover;
    colors.drag_border = glyph.border_strong;
    colors.drop_target = glyph.state_selected;
    colors.title_bar = glyph.bg_sidebar;
    colors.title_bar_border = glyph.border_default;
    colors.status_bar = glyph.bg_sidebar;
    colors.status_bar_border = glyph.border_default;
    colors.window_border = glyph.border_default;
    colors.red = glyph.palette_red;
    colors.green = glyph.palette_green;
    colors.blue = glyph.palette_blue;
    colors.yellow = glyph.palette_yellow;
    colors.magenta = glyph.palette_purple;
    colors.cyan = glyph.palette_cyan;
    colors
}

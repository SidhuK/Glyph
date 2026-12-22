pub mod built_in;
pub mod colors;
pub mod custom;
pub mod headings;

pub use built_in::{
    is_dark_theme_id, is_light_theme_id, is_reserved_theme_name, ThemeOption, DARK_THEMES,
    DEFAULT_DARK_THEME_ID, DEFAULT_LIGHT_THEME_ID, LIGHT_THEMES,
};
pub use colors::{custom_theme_variables, Appearance, Rgba};
pub use custom::{
    custom_theme_id, custom_theme_slug, custom_theme_template, custom_theme_template_json,
    is_custom_theme_id, normalize_custom_themes, parse_custom_theme, parse_custom_theme_json,
    CustomTheme, CustomThemeColors, CustomThemeError, CustomThemePalette,
};
pub use headings::{heading_palette, HeadingColors, HeadingPaletteId};

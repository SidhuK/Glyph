mod active;
mod appearance;
mod builtin;
pub mod color;
mod colors;
mod component_theme;
mod custom;
pub mod motion;
mod palettes;
mod scale;
mod settings;
mod shadows;
mod sidebar_palette;

pub use active::{ActiveTheme, Fonts, Theme};
pub use appearance::Appearance;
pub use builtin::{BuiltinThemes, ThemeDefinition};
pub use colors::Colors;
pub use custom::{CustomColors, CustomTheme, CustomThemeError, custom_theme_id};
pub use palettes::{
    ChipColors, CodeColors, HeadingPalette, HighlightColor, TagTone, TextColor,
    database_value_tone, tone_text,
};
pub use scale::{
    CornerStyle, IconScale, MAX_EDITOR_FONT_SIZE, MAX_UI_FONT_SIZE, MIN_EDITOR_FONT_SIZE,
    MIN_UI_FONT_SIZE, Radii, Scale, TextScale, compact_display_boost,
};
pub use settings::{AppearanceSettings, ThemeMode, WindowFrameStyle};
pub use shadows::ring;
pub use sidebar_palette::{SidebarColors, SidebarPalette};

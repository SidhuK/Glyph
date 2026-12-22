use gpui::SharedString;

use super::{
    custom::CustomTheme,
    palettes::HeadingPalette,
    scale::{CornerStyle, DEFAULT_EDITOR_FONT_SIZE, DEFAULT_UI_FONT_SIZE},
};

pub const DEFAULT_LIGHT_THEME: &str = "glyph-default";
pub const DEFAULT_DARK_THEME: &str = "glyph-default-dark";
pub const DEFAULT_UI_FONT: &str = "Geist";
pub const DEFAULT_MONO_FONT: &str = "JetBrains Mono";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
    #[default]
    System,
}

impl ThemeMode {
    pub const ALL: [Self; 3] = [Self::Light, Self::Dark, Self::System];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::System => "system",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.id() == id)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowFrameStyle {
    #[default]
    Frameless,
    Framed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AppearanceSettings {
    pub mode: ThemeMode,
    pub light_theme: SharedString,
    pub dark_theme: SharedString,
    pub custom_themes: Vec<CustomTheme>,
    pub ui_font: SharedString,
    pub editor_font: SharedString,
    pub heading_font: Option<SharedString>,
    pub mono_font: SharedString,
    pub ui_font_size: f32,
    pub editor_font_size: f32,
    pub corners: CornerStyle,
    pub window_frame: WindowFrameStyle,
    pub translucent: bool,
    pub heading_palette: HeadingPalette,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            mode: ThemeMode::default(),
            light_theme: DEFAULT_LIGHT_THEME.into(),
            dark_theme: DEFAULT_DARK_THEME.into(),
            custom_themes: Vec::new(),
            ui_font: DEFAULT_UI_FONT.into(),
            editor_font: DEFAULT_UI_FONT.into(),
            heading_font: None,
            mono_font: DEFAULT_MONO_FONT.into(),
            ui_font_size: DEFAULT_UI_FONT_SIZE,
            editor_font_size: DEFAULT_EDITOR_FONT_SIZE,
            corners: CornerStyle::default(),
            window_frame: WindowFrameStyle::default(),
            translucent: false,
            heading_palette: HeadingPalette::default(),
        }
    }
}

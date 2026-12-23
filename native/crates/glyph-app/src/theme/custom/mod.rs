use gpui::{Hsla, SharedString};
use serde_json::{Map, Value};

mod resolve;
#[cfg(test)]
mod tests;

use self::resolve::resolve;
use super::{
    appearance::Appearance,
    builtin::{BuiltinThemes, ThemeDefinition},
    color::parse_hex,
};

pub const CUSTOM_THEME_VERSION: u64 = 2;
pub const MAX_CUSTOM_THEME_NAME_LENGTH: usize = 40;
const CUSTOM_THEME_ID_PREFIX: &str = "custom:";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CustomThemeError {
    NotObject,
    LegacyVersion,
    UnsupportedVersion,
    InvalidName,
    MissingGroup(String),
    InvalidColor(String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CustomPalette {
    pub red: Hsla,
    pub orange: Hsla,
    pub yellow: Hsla,
    pub green: Hsla,
    pub cyan: Hsla,
    pub blue: Hsla,
    pub purple: Hsla,
    pub gray: Hsla,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CustomColors {
    pub background: Hsla,
    pub surface: Hsla,
    pub sidebar: Hsla,
    pub elevated: Hsla,
    pub canvas: Hsla,
    pub foreground: Hsla,
    pub border: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub link: Hsla,
    pub selection: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub info: Hsla,
    pub danger: Hsla,
    pub palette: CustomPalette,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CustomTheme {
    pub name: SharedString,
    pub light: CustomColors,
    pub dark: CustomColors,
}

pub fn custom_theme_id(name: &str) -> SharedString {
    format!("{CUSTOM_THEME_ID_PREFIX}{}", slug(name)).into()
}

fn slug(name: &str) -> String {
    let lowered = name.trim().to_lowercase();
    let words = lowered.split(|character: char| !character.is_alphanumeric());
    let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
    words.join("-")
}

struct Group<'a> {
    path: String,
    values: &'a Map<String, Value>,
}

impl<'a> Group<'a> {
    fn child(parent: &'a Map<String, Value>, path: &str) -> Result<Self, CustomThemeError> {
        let key = path.rsplit('.').next().unwrap_or(path);
        let values = parent.get(key).and_then(Value::as_object);
        Ok(Self {
            path: path.to_owned(),
            values: values.ok_or_else(|| CustomThemeError::MissingGroup(path.to_owned()))?,
        })
    }

    fn color(&self, key: &str) -> Result<Hsla, CustomThemeError> {
        let color = self.values.get(key).and_then(Value::as_str);
        color
            .and_then(parse_hex)
            .ok_or_else(|| CustomThemeError::InvalidColor(format!("{}.{key}", self.path)))
    }
}

fn parse_colors(theme: &Map<String, Value>, mode: &str) -> Result<CustomColors, CustomThemeError> {
    let group = Group::child(theme, mode)?;
    let palette = Group::child(group.values, &format!("{mode}.palette"))?;
    Ok(CustomColors {
        background: group.color("background")?,
        surface: group.color("surface")?,
        sidebar: group.color("sidebar")?,
        elevated: group.color("elevated")?,
        canvas: group.color("canvas")?,
        foreground: group.color("foreground")?,
        border: group.color("border")?,
        accent: group.color("accent")?,
        accent_hover: group.color("accentHover")?,
        link: group.color("link")?,
        selection: group.color("selection")?,
        success: group.color("success")?,
        warning: group.color("warning")?,
        info: group.color("info")?,
        danger: group.color("danger")?,
        palette: CustomPalette {
            red: palette.color("red")?,
            orange: palette.color("orange")?,
            yellow: palette.color("yellow")?,
            green: palette.color("green")?,
            cyan: palette.color("cyan")?,
            blue: palette.color("blue")?,
            purple: palette.color("purple")?,
            gray: palette.color("gray")?,
        },
    })
}

impl CustomTheme {
    pub fn parse(value: &Value) -> Result<Self, CustomThemeError> {
        let theme = value.as_object().ok_or(CustomThemeError::NotObject)?;
        match theme.get("version").and_then(Value::as_u64) {
            Some(1) => return Err(CustomThemeError::LegacyVersion),
            Some(CUSTOM_THEME_VERSION) => {}
            _ => return Err(CustomThemeError::UnsupportedVersion),
        }
        let name = theme.get("name").and_then(Value::as_str).unwrap_or("");
        let name = name.trim();
        let length = name.encode_utf16().count();
        if length > MAX_CUSTOM_THEME_NAME_LENGTH || slug(name).is_empty() {
            return Err(CustomThemeError::InvalidName);
        }
        Ok(Self {
            name: name.to_owned().into(),
            light: parse_colors(theme, "light")?,
            dark: parse_colors(theme, "dark")?,
        })
    }

    pub fn id(&self) -> SharedString {
        custom_theme_id(&self.name)
    }

    pub fn definition(&self, appearance: Appearance) -> ThemeDefinition {
        let source = match appearance {
            Appearance::Light => &self.light,
            Appearance::Dark => &self.dark,
        };
        let base = BuiltinThemes::get().base(appearance);
        ThemeDefinition {
            id: self.id(),
            label: self.name.clone(),
            appearance,
            colors: resolve(source, appearance, base.colors),
            sidebar_colors: None,
            sidebar_label_ink: base.sidebar_label_ink,
            window_frame_surface: base.window_frame_surface,
        }
    }
}

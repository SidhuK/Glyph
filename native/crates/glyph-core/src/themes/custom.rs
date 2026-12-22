use serde::Serialize;
use serde_json::Value;

const CUSTOM_THEME_VERSION: u32 = 2;
const CUSTOM_THEME_ID_PREFIX: &str = "custom:";
const MAX_CUSTOM_THEME_NAME_LENGTH: usize = 40;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CustomTheme {
    pub version: u32,
    pub name: String,
    pub light: CustomThemeColors,
    pub dark: CustomThemeColors,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomThemeColors {
    pub background: String,
    pub surface: String,
    pub sidebar: String,
    pub elevated: String,
    pub canvas: String,
    pub foreground: String,
    pub border: String,
    pub accent: String,
    pub accent_hover: String,
    pub link: String,
    pub selection: String,
    pub success: String,
    pub warning: String,
    pub info: String,
    pub danger: String,
    pub palette: CustomThemePalette,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CustomThemePalette {
    pub red: String,
    pub orange: String,
    pub yellow: String,
    pub green: String,
    pub cyan: String,
    pub blue: String,
    pub purple: String,
    pub gray: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CustomThemeError {
    NotJson(String),
    NotObject,
    LegacyVersion,
    UnsupportedVersion { supported: u32 },
    InvalidName { max: usize },
    MissingGroup { path: String },
    InvalidColor { path: String },
}

impl std::fmt::Display for CustomThemeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotJson(error) => write!(formatter, "theme file is not valid JSON: {error}"),
            Self::NotObject => formatter.write_str("theme file must contain a JSON object"),
            Self::LegacyVersion => {
                formatter.write_str("theme file uses the older version 1 format")
            }
            Self::UnsupportedVersion { supported } => {
                write!(formatter, "theme file must have version {supported}")
            }
            Self::InvalidName { max } => {
                write!(formatter, "theme name must have 1 to {max} characters")
            }
            Self::MissingGroup { path } => write!(formatter, "theme file is missing {path}"),
            Self::InvalidColor { path } => write!(formatter, "{path} must be a hex color"),
        }
    }
}

impl std::error::Error for CustomThemeError {}

pub fn custom_theme_template() -> CustomTheme {
    CustomTheme {
        version: CUSTOM_THEME_VERSION,
        name: "My Theme".into(),
        light: CustomThemeColors {
            background: "#FFFFFF".into(),
            surface: "#F7F6F3".into(),
            sidebar: "#F7F6F3".into(),
            elevated: "#F1F1EF".into(),
            canvas: "#F5F5F4".into(),
            foreground: "#37352F".into(),
            border: "#E3E2DE".into(),
            accent: "#3B5BDB".into(),
            accent_hover: "#2F4AC0".into(),
            link: "#3B5BDB".into(),
            selection: "#3B5BDB".into(),
            success: "#5B7F12".into(),
            warning: "#A16207".into(),
            info: "#1F5FA8".into(),
            danger: "#C2413B".into(),
            palette: CustomThemePalette {
                red: "#C2413B".into(),
                orange: "#C2570C".into(),
                yellow: "#A16207".into(),
                green: "#5B7F12".into(),
                cyan: "#0E7490".into(),
                blue: "#1F5FA8".into(),
                purple: "#7C3AED".into(),
                gray: "#78756D".into(),
            },
        },
        dark: CustomThemeColors {
            background: "#212121".into(),
            surface: "#171717".into(),
            sidebar: "#171717".into(),
            elevated: "#2B2B2B".into(),
            canvas: "#171717".into(),
            foreground: "#DCDCDC".into(),
            border: "#383838".into(),
            accent: "#7CB4FF".into(),
            accent_hover: "#A8CCFF".into(),
            link: "#7CB4FF".into(),
            selection: "#7CB4FF".into(),
            success: "#A3E635".into(),
            warning: "#FACC15".into(),
            info: "#69A1FB".into(),
            danger: "#F87171".into(),
            palette: CustomThemePalette {
                red: "#F87171".into(),
                orange: "#FB923C".into(),
                yellow: "#FACC15".into(),
                green: "#A3E635".into(),
                cyan: "#22D3EE".into(),
                blue: "#69A1FB".into(),
                purple: "#C084FC".into(),
                gray: "#A3A3A3".into(),
            },
        },
    }
}

pub fn custom_theme_template_json() -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(&custom_theme_template()).map(|json| format!("{json}\n"))
}

pub fn is_custom_theme_id(id: &str) -> bool {
    id.starts_with(CUSTOM_THEME_ID_PREFIX)
}

pub fn custom_theme_slug(name: &str) -> String {
    name.trim()
        .to_lowercase()
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

pub fn custom_theme_id(name: &str) -> String {
    format!("{CUSTOM_THEME_ID_PREFIX}{}", custom_theme_slug(name))
}

fn normalize_hex_color(value: &str) -> Option<String> {
    let digits = value.trim().strip_prefix('#')?;
    if !digits.chars().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    let full = match digits.len() {
        6 => digits.to_string(),
        3 => digits.chars().flat_map(|digit| [digit, digit]).collect(),
        _ => return None,
    };
    Some(format!("#{}", full.to_ascii_uppercase()))
}

fn read_group<'a>(source: &'a Value, key: &str, path: &str) -> Result<&'a Value, CustomThemeError> {
    source
        .get(key)
        .filter(|value| value.is_object())
        .ok_or_else(|| CustomThemeError::MissingGroup { path: path.into() })
}

fn read_hex(source: &Value, prefix: &str, key: &str) -> Result<String, CustomThemeError> {
    source
        .get(key)
        .and_then(Value::as_str)
        .and_then(normalize_hex_color)
        .ok_or_else(|| CustomThemeError::InvalidColor {
            path: format!("{prefix}.{key}"),
        })
}

fn parse_palette(source: &Value, prefix: &str) -> Result<CustomThemePalette, CustomThemeError> {
    let hex = |key: &str| read_hex(source, prefix, key);
    Ok(CustomThemePalette {
        red: hex("red")?,
        orange: hex("orange")?,
        yellow: hex("yellow")?,
        green: hex("green")?,
        cyan: hex("cyan")?,
        blue: hex("blue")?,
        purple: hex("purple")?,
        gray: hex("gray")?,
    })
}

fn parse_colors(theme: &Value, mode: &str) -> Result<CustomThemeColors, CustomThemeError> {
    let source = read_group(theme, mode, mode)?;
    let hex = |key: &str| read_hex(source, mode, key);
    let palette_path = format!("{mode}.palette");
    Ok(CustomThemeColors {
        background: hex("background")?,
        surface: hex("surface")?,
        sidebar: hex("sidebar")?,
        elevated: hex("elevated")?,
        canvas: hex("canvas")?,
        foreground: hex("foreground")?,
        border: hex("border")?,
        accent: hex("accent")?,
        accent_hover: hex("accentHover")?,
        link: hex("link")?,
        selection: hex("selection")?,
        success: hex("success")?,
        warning: hex("warning")?,
        info: hex("info")?,
        danger: hex("danger")?,
        palette: parse_palette(read_group(source, "palette", &palette_path)?, &palette_path)?,
    })
}

pub fn parse_custom_theme(value: &Value) -> Result<CustomTheme, CustomThemeError> {
    if !value.is_object() {
        return Err(CustomThemeError::NotObject);
    }
    match value.get("version").and_then(Value::as_f64) {
        Some(1.0) => return Err(CustomThemeError::LegacyVersion),
        Some(2.0) => {}
        _ => {
            return Err(CustomThemeError::UnsupportedVersion {
                supported: CUSTOM_THEME_VERSION,
            })
        }
    }
    let name = value
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim();
    if name.encode_utf16().count() > MAX_CUSTOM_THEME_NAME_LENGTH
        || custom_theme_slug(name).is_empty()
    {
        return Err(CustomThemeError::InvalidName {
            max: MAX_CUSTOM_THEME_NAME_LENGTH,
        });
    }
    Ok(CustomTheme {
        version: CUSTOM_THEME_VERSION,
        name: name.to_string(),
        light: parse_colors(value, "light")?,
        dark: parse_colors(value, "dark")?,
    })
}

pub fn parse_custom_theme_json(json: &str) -> Result<CustomTheme, CustomThemeError> {
    let value =
        serde_json::from_str(json).map_err(|error| CustomThemeError::NotJson(error.to_string()))?;
    parse_custom_theme(&value)
}

pub fn normalize_custom_themes(value: Option<&Value>) -> Vec<CustomTheme> {
    let mut themes: Vec<CustomTheme> = Vec::new();
    for theme in value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| parse_custom_theme(entry).ok())
    {
        let id = custom_theme_id(&theme.name);
        match themes
            .iter_mut()
            .find(|existing| custom_theme_id(&existing.name) == id)
        {
            Some(existing) => *existing = theme,
            None => themes.push(theme),
        }
    }
    themes
}

#[cfg(test)]
#[path = "custom_tests.rs"]
mod tests;

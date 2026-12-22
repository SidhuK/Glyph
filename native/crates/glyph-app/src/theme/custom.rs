use gpui::{Hsla, SharedString};
use serde_json::{Map, Value};

use super::{
    appearance::Appearance,
    builtin::{BuiltinThemes, ThemeDefinition},
    color::{fade, mix, mix_oklab, parse_hex},
    colors::Colors,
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
            sidebar_label_ink: base.sidebar_label_ink,
            window_frame_surface: base.window_frame_surface,
        }
    }
}

fn resolve(source: &CustomColors, appearance: Appearance, base: Colors) -> Colors {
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

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use gpui::Rgba;
    use serde::Deserialize;

    use super::*;

    #[derive(Deserialize)]
    struct Resolved {
        colors: HashMap<String, [f32; 4]>,
    }

    #[derive(Deserialize)]
    struct Fixture {
        theme: Value,
        light: Resolved,
        dark: Resolved,
    }

    fn fixtures() -> Vec<Fixture> {
        let json = include_str!("../../tests/fixtures/custom-themes.json");
        serde_json::from_str(json).unwrap()
    }

    fn differences(definition: &ThemeDefinition, expected: &Resolved) -> Vec<String> {
        let mut found = Vec::new();
        for token in Colors::TOKENS {
            let actual = Rgba::from(definition.colors.token(token).unwrap());
            let actual = [actual.r, actual.g, actual.b, actual.a];
            let expected = expected.colors[*token];
            let same = actual
                .iter()
                .zip(expected)
                .all(|(left, right)| (left - right).abs() < 0.004);
            if !same {
                found.push(format!("{token}: {actual:?} instead of {expected:?}"));
            }
        }
        found
    }

    #[test]
    fn resolves_the_same_colors_as_the_stylesheet() {
        for fixture in fixtures() {
            let theme = CustomTheme::parse(&fixture.theme).unwrap();
            let light = differences(&theme.definition(Appearance::Light), &fixture.light);
            let dark = differences(&theme.definition(Appearance::Dark), &fixture.dark);
            assert!(light.is_empty() && dark.is_empty(), "{light:#?} {dark:#?}");
        }
    }

    #[test]
    fn rejects_unreadable_themes() {
        let mut value = fixtures().remove(0).theme;
        assert_eq!(custom_theme_id("  My  Théme! "), "custom:my-théme");
        value["light"]["accent"] = "red".into();
        assert_eq!(
            CustomTheme::parse(&value),
            Err(CustomThemeError::InvalidColor("light.accent".into()))
        );
        value["version"] = 1.into();
        assert_eq!(
            CustomTheme::parse(&value),
            Err(CustomThemeError::LegacyVersion)
        );
    }
}

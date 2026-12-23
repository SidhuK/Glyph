use std::{collections::HashMap, sync::LazyLock};

use gpui::{Hsla, SharedString};
use serde::Deserialize;

use super::{appearance::Appearance, color::from_channels, colors::Colors};
use crate::assets::embedded;

#[derive(Deserialize)]
struct Dump {
    bases: Bases,
    themes: Vec<DumpedTheme>,
}

#[derive(Deserialize)]
struct Bases {
    light: Tokens,
    dark: Tokens,
}

#[derive(Deserialize)]
struct DumpedTheme {
    id: String,
    label: String,
    mode: Appearance,
    #[serde(flatten)]
    tokens: Tokens,
    sidebar: Option<HashMap<String, [f32; 4]>>,
}

#[derive(Deserialize)]
pub(super) struct Tokens {
    colors: HashMap<String, [f32; 4]>,
    percentages: HashMap<String, f32>,
}

#[derive(Clone, Debug)]
pub struct ThemeDefinition {
    pub id: SharedString,
    pub label: SharedString,
    pub appearance: Appearance,
    pub colors: Colors,
    pub sidebar_colors: Option<Colors>,
    pub sidebar_label_ink: f32,
    pub window_frame_surface: Option<Hsla>,
}

impl ThemeDefinition {
    pub(super) fn from_tokens(
        id: SharedString,
        label: SharedString,
        appearance: Appearance,
        tokens: &Tokens,
    ) -> Self {
        Self {
            id,
            label,
            appearance,
            colors: dumped_colors(&tokens.colors),
            sidebar_colors: None,
            sidebar_label_ink: tokens.percentages["sidebar-label-ink"],
            window_frame_surface: tokens
                .colors
                .get("window-frame-surface")
                .copied()
                .map(from_channels),
        }
    }
}

fn dumped_colors(dumped: &HashMap<String, [f32; 4]>) -> Colors {
    Colors::from_tokens(|token| {
        let channels = dumped.get(token);
        from_channels(*channels.unwrap_or_else(|| panic!("theme token {token}")))
    })
}

pub struct BuiltinThemes {
    pub light_base: ThemeDefinition,
    pub dark_base: ThemeDefinition,
    pub all: Vec<ThemeDefinition>,
}

static BUILTIN: LazyLock<BuiltinThemes> = LazyLock::new(|| {
    let json = embedded("themes/builtin.json").expect("theme dump is embedded");
    let dump: Dump = serde_json::from_slice(json).expect("theme dump is valid");
    let base =
        |appearance, tokens| ThemeDefinition::from_tokens("".into(), "".into(), appearance, tokens);
    BuiltinThemes {
        light_base: base(Appearance::Light, &dump.bases.light),
        dark_base: base(Appearance::Dark, &dump.bases.dark),
        all: dump
            .themes
            .iter()
            .map(|theme| ThemeDefinition {
                sidebar_colors: theme.sidebar.as_ref().map(dumped_colors),
                ..ThemeDefinition::from_tokens(
                    theme.id.clone().into(),
                    theme.label.clone().into(),
                    theme.mode,
                    &theme.tokens,
                )
            })
            .collect(),
    }
});

impl BuiltinThemes {
    pub fn get() -> &'static Self {
        &BUILTIN
    }

    pub fn base(&self, appearance: Appearance) -> &ThemeDefinition {
        match appearance {
            Appearance::Light => &self.light_base,
            Appearance::Dark => &self.dark_base,
        }
    }

    pub fn list(&self, appearance: Appearance) -> impl Iterator<Item = &ThemeDefinition> {
        self.all
            .iter()
            .filter(move |theme| theme.appearance == appearance)
    }

    pub fn find(&self, appearance: Appearance, id: &str) -> Option<&ThemeDefinition> {
        self.list(appearance).find(|theme| theme.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_every_shipped_theme() {
        let themes = BuiltinThemes::get();
        assert_eq!(themes.list(Appearance::Light).count(), 20);
        assert_eq!(themes.list(Appearance::Dark).count(), 22);
        let nord = themes.find(Appearance::Dark, "nord-dark").unwrap();
        assert_eq!(
            nord.colors.token("bg-primary"),
            Some(nord.colors.bg_primary)
        );
    }
}

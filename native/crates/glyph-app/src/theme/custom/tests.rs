use std::collections::HashMap;

use gpui::Rgba;
use serde::Deserialize;

use super::*;
use crate::theme::Colors;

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
    let json = include_str!("../../../tests/fixtures/custom-themes.json");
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

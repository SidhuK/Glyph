use serde_json::json;

use super::*;

#[test]
fn template_round_trips() {
    let json = custom_theme_template_json().unwrap();
    assert!(json.starts_with("{\n  \"version\": 2,\n  \"name\": \"My Theme\",\n  \"light\": {"));
    assert_eq!(parse_custom_theme_json(&json), Ok(custom_theme_template()));
}

#[test]
fn reports_what_is_wrong() {
    let mut theme = serde_json::to_value(custom_theme_template()).unwrap();
    theme["light"]["accentHover"] = json!("blue");
    assert_eq!(
        parse_custom_theme(&theme),
        Err(CustomThemeError::InvalidColor {
            path: "light.accentHover".into()
        })
    );
    theme["light"]["palette"] = json!(null);
    theme["light"]["accentHover"] = json!("#abc");
    assert_eq!(
        parse_custom_theme(&theme),
        Err(CustomThemeError::MissingGroup {
            path: "light.palette".into()
        })
    );
    assert_eq!(
        parse_custom_theme(&json!({ "version": 1 })),
        Err(CustomThemeError::LegacyVersion)
    );
}

#[test]
fn normalizing_drops_bad_entries_and_keeps_the_last_duplicate() {
    let first = serde_json::to_value(custom_theme_template()).unwrap();
    let mut second = first.clone();
    second["name"] = json!("my  theme");
    let themes = normalize_custom_themes(Some(&json!([first, { "version": 1 }, second])));
    assert_eq!(themes.len(), 1);
    assert_eq!(themes[0].name, "my  theme");
}

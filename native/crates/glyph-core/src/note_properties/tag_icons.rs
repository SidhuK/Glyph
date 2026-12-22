use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;

use super::tag_icon_aliases::TAG_ICON_ALIASES;
use crate::tag_appearance::types::TagAppearance;

static UNSUPPORTED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[^a-z0-9_/-]").expect("tag icon pattern is valid"));

pub const DEFAULT_TAG_ICON: &str = "tag";

pub fn ascii_tag_key(tag: &str) -> Option<String> {
    let lowered = tag.trim().trim_start_matches('#').to_lowercase();
    let dashed = lowered
        .split(char::is_whitespace)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let key = UNSUPPORTED.replace_all(&dashed, "").into_owned();
    (!key.is_empty()).then_some(key)
}

fn tag_icon_key(tag: &str) -> Option<String> {
    ascii_tag_key(tag).filter(|key| key.split('/').all(|segment| !segment.is_empty()))
}

fn alias_icon(name: &str) -> Option<&'static str> {
    TAG_ICON_ALIASES
        .iter()
        .find(|(alias, _)| *alias == name)
        .map(|(_, icon)| *icon)
}

fn picked_icon<'a>(
    tag: &str,
    key: Option<&str>,
    appearance: &'a BTreeMap<String, TagAppearance>,
) -> Option<&'a str> {
    let entry = appearance
        .get(tag)
        .or_else(|| appearance.get(tag.trim()))
        .or_else(|| appearance.get(key?))
        .or_else(|| appearance.get(&format!("#{}", key?)))?;
    let icon = entry.icon.as_deref().unwrap_or_default().trim();
    Some(if icon.is_empty() {
        DEFAULT_TAG_ICON
    } else {
        icon
    })
}

pub fn tag_icon<'a>(
    tag: &str,
    appearance: &'a BTreeMap<String, TagAppearance>,
    beautiful_tags: bool,
) -> &'a str {
    let key = tag_icon_key(tag);
    if let Some(icon) = picked_icon(tag, key.as_deref(), appearance) {
        return icon;
    }
    let Some(key) = key.filter(|_| beautiful_tags) else {
        return DEFAULT_TAG_ICON;
    };
    let (root, leaf) = (key.split('/').next(), key.rsplit('/').next());
    alias_icon(&key)
        .or_else(|| root.and_then(alias_icon))
        .or_else(|| leaf.and_then(alias_icon))
        .unwrap_or(DEFAULT_TAG_ICON)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::databases::icons::icon_option;

    #[test]
    fn a_picked_icon_wins_over_the_alias() {
        let picked = |icon: Option<&str>| TagAppearance {
            icon: icon.map(str::to_string),
        };
        let appearance = BTreeMap::from([
            ("work".to_string(), picked(Some("rocket"))),
            ("music".to_string(), picked(None)),
        ]);
        assert_eq!(tag_icon("#Work", &appearance, true), "rocket");
        assert_eq!(tag_icon("music", &appearance, true), "tag");
        assert_eq!(tag_icon("work/coffee", &appearance, true), "briefcase");
        assert_eq!(tag_icon("client/coffee", &appearance, true), "coffee");
        assert_eq!(tag_icon("client/coffee", &appearance, false), "tag");
    }

    #[test]
    fn every_alias_names_a_real_icon() {
        for (alias, icon) in TAG_ICON_ALIASES {
            assert!(icon_option(icon).is_some(), "{alias} -> {icon}");
        }
    }
}

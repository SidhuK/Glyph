use std::{collections::HashMap, sync::LazyLock};

use gpui::SharedString;
use serde::Deserialize;

use crate::{
    assets::{IconName, embedded},
    ui::{Glyph, Icon},
};

#[derive(Clone, Debug, Deserialize)]
pub struct CatalogIcon {
    pub id: SharedString,
    pub label: SharedString,
    icon: String,
    pub category: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CatalogEmoji {
    pub id: SharedString,
    pub label: SharedString,
}

#[derive(Debug, Deserialize)]
pub struct EmojiGroup {
    pub id: String,
    pub options: Vec<CatalogEmoji>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppearanceCatalog {
    pub categories: Vec<String>,
    pub icons: Vec<CatalogIcon>,
    pub tag_aliases: HashMap<String, String>,
    pub emoji_groups: Vec<EmojiGroup>,
}

static CATALOG: LazyLock<AppearanceCatalog> = LazyLock::new(|| {
    let bytes = embedded("icon-catalog.json").expect("the icon catalog is embedded");
    serde_json::from_slice(bytes).expect("the icon catalog is valid")
});

impl AppearanceCatalog {
    pub fn get() -> &'static Self {
        &CATALOG
    }

    pub fn icon(&self, id: &str) -> Option<&CatalogIcon> {
        self.icons.iter().find(|icon| icon.id.as_ref() == id)
    }

    pub fn emoji(&self, id: &str) -> Option<&CatalogEmoji> {
        self.emoji_groups
            .iter()
            .flat_map(|group| &group.options)
            .find(|emoji| emoji.id.as_ref() == id)
    }
}

impl CatalogIcon {
    pub fn name(&self) -> IconName {
        IconName::from_name(&self.icon).expect("catalog icons are exported")
    }
}

pub fn is_emoji(id: &str) -> bool {
    id.chars().any(|character| !character.is_ascii())
}

pub fn appearance_glyph(id: &str) -> Option<Glyph> {
    if is_emoji(id) {
        return Some(Glyph::Emoji(id.to_owned().into()));
    }
    let icon = AppearanceCatalog::get().icon(id)?;
    Some(Glyph::Icon(Icon::new(icon.name())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_catalog_icon_has_an_exported_file() {
        let catalog = AppearanceCatalog::get();
        assert!(catalog.icons.len() > 100);
        for icon in &catalog.icons {
            assert!(embedded(&icon.name().path()).is_some(), "{}", icon.id);
        }
        for alias in catalog.tag_aliases.values() {
            assert!(catalog.icon(alias).is_some(), "{alias}");
        }
        assert!(catalog.emoji("😀").is_some());
        assert!(matches!(appearance_glyph("🚀"), Some(Glyph::Emoji(_))));
        assert!(appearance_glyph("no-such-icon").is_none());
    }
}

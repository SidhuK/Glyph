use serde_json::Value;

use super::setting::SpaceSetting;
use super::store::SettingsEntries;
use crate::rel_path::normalize_rel_path;
use crate::Core;

pub(super) const SPACE_SCOPED_SETTINGS: &str = "space.scopedSettings";
pub(super) const TEMPLATES_FOLDER: &str = "templates.folder";
pub(super) const TEMPLATES_FOLDER_FIELD: &str = "templatesFolder";

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum SettingsScope {
    #[default]
    Global,
    Space(String),
}

impl SettingsScope {
    pub fn space(path: &str) -> Self {
        let path = path.trim();
        if path.is_empty() {
            Self::Global
        } else {
            Self::Space(path.to_string())
        }
    }

    pub fn for_window(core: &Core, window: &str) -> Self {
        core.space()
            .root_for_window(window)
            .map_or(Self::Global, |root| Self::space(&root.to_string_lossy()))
    }

    pub fn space_path(&self) -> Option<&str> {
        match self {
            Self::Global => None,
            Self::Space(path) => Some(path),
        }
    }

    fn stored<'a>(
        &self,
        entries: &'a SettingsEntries,
        key: &str,
        field: &str,
    ) -> Option<&'a Value> {
        match self {
            Self::Global => entries.get(key),
            Self::Space(path) => entries.get(SPACE_SCOPED_SETTINGS)?.get(path)?.get(field),
        }
    }

    pub(super) fn read<T>(&self, entries: &SettingsEntries, setting: &SpaceSetting<T>) -> T {
        setting.from_stored(self.stored(entries, setting.key, setting.field))
    }

    pub(super) fn templates_folder(&self, entries: &SettingsEntries) -> Option<String> {
        self.stored(entries, TEMPLATES_FOLDER, TEMPLATES_FOLDER_FIELD)
            .and_then(Value::as_str)
            .map(normalize_rel_path)
    }
}

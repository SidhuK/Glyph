pub mod app_settings;
mod catalog_entries;
pub mod connections_graph;
pub mod editable;
pub mod editable_choices;
pub mod editor_settings;
pub mod folio_visibility;
pub mod load;
pub mod model;
pub mod options;
pub mod parse;
pub mod people_mentions;
pub mod recent;
pub mod scope;
pub mod search;
pub mod setting;
pub mod shortcut_bindings;
pub mod sidebar;
pub mod space_settings;
pub mod store;
pub mod write;

pub use connections_graph::ConnectionsGraphOptions;
pub use editable::{
    editable_setting, editable_setting_write, editable_settings, EditableScope, EditableSetting,
    SettingControl, SettingEditError,
};
pub use editable_choices::{ChoiceLabel, SettingChoice};
pub use folio_visibility::{FolioArea, FolioDetail, FolioVisibility};
pub use load::{settings_load, settings_load_for_window};
pub use model::*;
pub use options::*;
pub use people_mentions::{people_mentions_as_tags_set, people_mentions_as_tags_sync};
pub use recent::*;
pub use scope::SettingsScope;
pub use search::{
    search_settings, settings_search_entries, SettingsSearchEntry, SettingsSearchFilter,
    SettingsTab, SettingsTabGroup, SETTINGS_TAB_GROUPS,
};
pub use setting::{Setting, SpaceSetting};
pub use shortcut_bindings::{
    effective_shortcut_bindings, find_shortcut_conflict, shortcut_binding_reset,
    shortcut_binding_set, ShortcutBindings,
};
pub use sidebar::{default_sidebar_order, SidebarCalendarSettings, SidebarItem, SidebarVisibility};
pub use store::{SettingsEntries, SettingsStore};
pub use write::{
    setting_write, settings_set_templates_folder, settings_write_sidebar_layout,
    space_setting_write,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettingsChange {
    pub space_path: Option<String>,
    pub keys: Vec<String>,
}

#[cfg(test)]
mod tests;

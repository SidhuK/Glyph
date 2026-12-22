use serde::Serialize;
use serde_json::{Map, Value};

use super::app_settings::{DEVELOPER_MODE, DIAGNOSTIC_LOGGING, SIDEBAR_ORDER, SIDEBAR_VISIBILITY};
use super::scope::{
    SettingsScope, SPACE_SCOPED_SETTINGS, TEMPLATES_FOLDER, TEMPLATES_FOLDER_FIELD,
};
use super::setting::{normalized_json, Setting, SpaceSetting};
use super::sidebar::{SidebarItem, SidebarVisibility};
use super::space_settings::{
    TEMPLATES_DAILY_NOTE_TEMPLATE, TEMPLATES_MONTHLY_NOTE_TEMPLATE,
    TEMPLATES_QUARTERLY_NOTE_TEMPLATE, TEMPLATES_WEEKLY_NOTE_TEMPLATE,
};
use super::store::SettingsEntries;
use super::SettingsChange;
use crate::rel_path::normalize_rel_path;
use crate::Core;

pub fn setting_write<T: Serialize>(
    core: &Core,
    setting: &Setting<T>,
    value: &T,
) -> Result<(), String> {
    let (_, json) = normalized_json(value, setting.parse, setting.default)?;
    core.settings().update(|entries| {
        entries.insert(setting.key.to_string(), json);
        Ok(())
    })?;
    let synced = sync_native_state(core, setting.key);
    announce(core, &SettingsScope::Global, &[setting.key]);
    synced
}

fn sync_native_state(core: &Core, key: &str) -> Result<(), String> {
    if key == DEVELOPER_MODE.key || key == DIAGNOSTIC_LOGGING.key {
        crate::diagnostics::sync_logging(core)?;
    }
    Ok(())
}

pub fn space_setting_write<T: Serialize>(
    core: &Core,
    setting: &SpaceSetting<T>,
    value: &T,
    scope: &SettingsScope,
) -> Result<(), String> {
    let (normalized, json) = normalized_json(value, setting.parse, setting.default)?;
    (setting.validate)(&normalized)?;
    core.settings().update(|entries| {
        store_scoped(entries, scope, setting.key, setting.field, json);
        Ok(())
    })?;
    announce(core, scope, &[setting.key]);
    Ok(())
}

fn object_entry<'a>(value: &'a mut Value, key: &str) -> &'a mut Value {
    if !value.is_object() {
        *value = Value::Object(Map::new());
    }
    &mut value[key]
}

fn store_scoped(
    entries: &mut SettingsEntries,
    scope: &SettingsScope,
    key: &str,
    field: &str,
    value: Value,
) {
    match scope {
        SettingsScope::Space(path) => {
            let spaces = entries
                .entry(SPACE_SCOPED_SETTINGS.to_string())
                .or_insert(Value::Null);
            *object_entry(object_entry(spaces, path), field) = value;
        }
        SettingsScope::Global if value.is_null() => {
            entries.remove(key);
        }
        SettingsScope::Global => {
            entries.insert(key.to_string(), value);
        }
    }
}

pub fn settings_set_templates_folder(
    core: &Core,
    folder: Option<&str>,
    scope: &SettingsScope,
) -> Result<(), String> {
    let folder = folder.map(normalize_rel_path);
    let templates = [
        &TEMPLATES_DAILY_NOTE_TEMPLATE,
        &TEMPLATES_WEEKLY_NOTE_TEMPLATE,
        &TEMPLATES_MONTHLY_NOTE_TEMPLATE,
        &TEMPLATES_QUARTERLY_NOTE_TEMPLATE,
    ];
    let mut changed = vec![TEMPLATES_FOLDER];
    if folder.is_none() {
        changed.extend(templates.iter().map(|template| template.key));
    }
    core.settings().update(|entries| {
        if folder.is_none() {
            for template in templates {
                store_scoped(entries, scope, template.key, template.field, Value::Null);
            }
        }
        store_scoped(
            entries,
            scope,
            TEMPLATES_FOLDER,
            TEMPLATES_FOLDER_FIELD,
            folder.map_or(Value::Null, Value::String),
        );
        Ok(())
    })?;
    announce(core, scope, &changed);
    Ok(())
}

pub fn settings_write_sidebar_layout(
    core: &Core,
    visibility: &SidebarVisibility,
    order: &[SidebarItem],
) -> Result<(), String> {
    let (_, visibility) = normalized_json(
        visibility,
        SIDEBAR_VISIBILITY.parse,
        SIDEBAR_VISIBILITY.default,
    )?;
    let (_, order) = normalized_json(&order.to_vec(), SIDEBAR_ORDER.parse, SIDEBAR_ORDER.default)?;
    core.settings().update(|entries| {
        entries.insert(SIDEBAR_VISIBILITY.key.to_string(), visibility);
        entries.insert(SIDEBAR_ORDER.key.to_string(), order);
        Ok(())
    })?;
    announce(
        core,
        &SettingsScope::Global,
        &[SIDEBAR_VISIBILITY.key, SIDEBAR_ORDER.key],
    );
    Ok(())
}

pub fn settings_reload(core: &Core) -> Result<(), String> {
    let before = core.settings().entries();
    core.settings().reload()?;
    let after = core.settings().entries();
    let changed: Vec<&str> = before
        .keys()
        .chain(after.keys().filter(|key| !before.contains_key(*key)))
        .filter(|key| before.get(*key) != after.get(*key))
        .map(String::as_str)
        .collect();
    if !changed.is_empty() {
        announce(core, &SettingsScope::Global, &changed);
    }
    Ok(())
}

pub(super) fn announce(core: &Core, scope: &SettingsScope, keys: &[&str]) {
    core.emit(SettingsChange {
        space_path: scope.space_path().map(str::to_string),
        keys: keys.iter().map(|key| (*key).to_string()).collect(),
    });
}

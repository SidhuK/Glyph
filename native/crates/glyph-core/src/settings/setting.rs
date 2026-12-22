use serde::Serialize;
use serde_json::Value;

use super::store::SettingsEntries;

pub struct Setting<T> {
    pub key: &'static str,
    pub search_id: Option<&'static str>,
    pub default: fn() -> T,
    pub(super) parse: fn(&Value) -> Option<T>,
}

impl<T> Setting<T> {
    pub fn load(&self, entries: &SettingsEntries) -> T {
        normalized(entries.get(self.key), self.parse, self.default)
    }
}

pub struct SpaceSetting<T> {
    pub key: &'static str,
    pub field: &'static str,
    pub search_id: Option<&'static str>,
    pub default: fn() -> T,
    pub(super) parse: fn(&Value) -> Option<T>,
    pub(super) validate: fn(&T) -> Result<(), &'static str>,
}

impl<T> SpaceSetting<T> {
    pub(super) fn from_stored(&self, stored: Option<&Value>) -> T {
        let value = normalized(stored, self.parse, self.default);
        if (self.validate)(&value).is_ok() {
            value
        } else {
            (self.default)()
        }
    }
}

fn normalized<T>(stored: Option<&Value>, parse: fn(&Value) -> Option<T>, default: fn() -> T) -> T {
    stored.and_then(parse).unwrap_or_else(default)
}

pub(super) fn normalized_json<T: Serialize>(
    value: &T,
    parse: fn(&Value) -> Option<T>,
    default: fn() -> T,
) -> Result<(T, Value), String> {
    let requested = serde_json::to_value(value).map_err(|error| error.to_string())?;
    let value = normalized(Some(&requested), parse, default);
    let json = serde_json::to_value(&value).map_err(|error| error.to_string())?;
    Ok((value, json))
}

pub(super) fn on() -> bool {
    true
}

pub(super) fn off() -> bool {
    false
}

pub(super) fn accept<T>(_: &T) -> Result<(), &'static str> {
    Ok(())
}

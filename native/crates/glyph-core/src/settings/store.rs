use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::Value;

use crate::io_atomic;

pub type SettingsEntries = BTreeMap<String, Value>;

pub struct SettingsStore {
    path: PathBuf,
    entries: Mutex<SettingsEntries>,
}

fn read_entries(path: &Path) -> Result<Option<SettingsEntries>, String> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|error| format!("settings file is not valid JSON: {error}")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

impl SettingsStore {
    pub(crate) fn open(path: PathBuf) -> Self {
        let entries = read_entries(&path).unwrap_or_else(|error| {
            tracing::warn!(%error, "could not read settings, starting from the defaults");
            None
        });
        Self {
            path,
            entries: Mutex::new(entries.unwrap_or_default()),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn entries(&self) -> SettingsEntries {
        self.lock().clone()
    }

    pub fn get(&self, key: &str) -> Option<Value> {
        self.lock().get(key).cloned()
    }

    pub fn is_on(&self, key: &str) -> bool {
        self.lock().get(key).and_then(Value::as_bool) == Some(true)
    }

    pub fn reload(&self) -> Result<(), String> {
        let mut entries = self.lock();
        if let Some(next) = read_entries(&self.path)? {
            *entries = next;
        }
        Ok(())
    }

    pub(crate) fn update<T>(
        &self,
        change: impl FnOnce(&mut SettingsEntries) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut entries = self.lock();
        let mut next = match read_entries(&self.path) {
            Ok(Some(on_disk)) => on_disk,
            Ok(None) => entries.clone(),
            Err(error) => {
                self.keep_unreadable_file(&error)?;
                entries.clone()
            }
        };
        let result = change(&mut next)?;
        let bytes = serde_json::to_vec_pretty(&next).map_err(|error| error.to_string())?;
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        io_atomic::write_atomic(&self.path, &bytes).map_err(|error| error.to_string())?;
        *entries = next;
        Ok(result)
    }

    fn keep_unreadable_file(&self, error: &str) -> Result<(), String> {
        let backup = self.path.with_extension("unreadable.json");
        tracing::warn!(%error, backup = %backup.display(), "keeping a copy of the unreadable settings");
        io_atomic::copy_atomic(&self.path, &backup).map_err(|error| error.to_string())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, SettingsEntries> {
        self.entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

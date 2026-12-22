mod store;

pub use store::{SettingsEntries, SettingsStore};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettingsChange {
    pub space_path: Option<String>,
    pub keys: Vec<String>,
}

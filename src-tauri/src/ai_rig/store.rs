use crate::{glyph_paths, io_atomic};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::HashMap;
use std::{path::Path, path::PathBuf};
use tauri::{AppHandle, Manager};

use super::types::{AiProfile, AiProviderKind};

const AI_STORE_FILE: &str = "ai.json";

#[derive(Default, Serialize, Deserialize, Clone, PartialEq)]
pub struct AiStore {
    #[serde(default, deserialize_with = "deserialize_known_profiles")]
    pub profiles: Vec<AiProfile>,
    #[serde(default)]
    pub active_profile_id: Option<String>,
}

fn deserialize_known_profiles<'de, D>(deserializer: D) -> Result<Vec<AiProfile>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let values = Vec::<serde_json::Value>::deserialize(deserializer)?;
    Ok(values
        .into_iter()
        .filter_map(|value| serde_json::from_value(value).ok())
        .collect())
}

pub fn store_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    Ok(dir.join(AI_STORE_FILE))
}

pub fn store_path_for_space(app: &AppHandle, space_root: Option<&Path>) -> Result<PathBuf, String> {
    match space_root {
        Some(root) => Ok(glyph_paths::ensure_glyph_app_dir(root)?.join(AI_STORE_FILE)),
        None => store_path(app),
    }
}

pub fn read_json_or_default<T>(path: &Path, file_name: &str) -> Result<T, String>
where
    T: Default + DeserializeOwned,
{
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(T::default()),
        Err(error) => return Err(format!("Could not read {file_name}: {error}")),
    };
    serde_json::from_slice(&bytes).map_err(|error| {
        format!(
            "{file_name} is damaged (line {}, column {}) and was left unchanged. Repair it, or delete it to start over, in this space's .glyph/Glyph folder.",
            error.line(),
            error.column()
        )
    })
}

fn read_normalized_store(path: &Path) -> Result<AiStore, String> {
    let stored: AiStore = read_json_or_default(path, AI_STORE_FILE)?;
    let mut normalized = stored.clone();
    ensure_default_profiles(&mut normalized);
    if normalized != stored {
        write_store(path, &normalized)?;
    }
    Ok(normalized)
}

pub fn normalized_store_for_space(
    app: &AppHandle,
    space_root: Option<&Path>,
) -> Result<AiStore, String> {
    read_normalized_store(&store_path_for_space(app, space_root)?)
}

pub fn write_store(path: &Path, store: &AiStore) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(store).map_err(|e| e.to_string())?;
    io_atomic::write_atomic(path, &bytes).map_err(|e| e.to_string())
}

fn ensure_default_profiles(store: &mut AiStore) {
    let active_provider = store.active_profile_id.as_deref().and_then(|active_id| {
        store
            .profiles
            .iter()
            .find(|profile| profile.id == active_id)
            .map(|profile| profile.provider.clone())
    });

    let mut by_provider: HashMap<&'static str, AiProfile> = HashMap::new();
    for profile in store.profiles.drain(..) {
        by_provider
            .entry(profile.provider.key())
            .or_insert_with(|| profile);
    }

    let defaults = [
        (AiProviderKind::Openai, "", None, false),
        (AiProviderKind::OpenaiCompat, "", None, false),
        (AiProviderKind::Openrouter, "", None, false),
        (AiProviderKind::Anthropic, "", None, false),
        (AiProviderKind::Gemini, "", None, false),
        (AiProviderKind::Ollama, "", None, true),
        (
            AiProviderKind::LlamaCpp,
            "",
            Some("http://localhost:8080/v1"),
            true,
        ),
        (AiProviderKind::CodexChatgpt, "codex", None, false),
        (AiProviderKind::ClaudeCode, "default", None, false),
        (AiProviderKind::Cursor, "auto", None, false),
        (AiProviderKind::Grok, "grok-build", None, false),
        (AiProviderKind::Opencode, "", None, true),
        (AiProviderKind::Pi, "", None, true),
    ];

    store.profiles = defaults
        .into_iter()
        .map(|(provider, model, base_url, allow_private_hosts)| {
            let existing = by_provider.remove(provider.key());
            let mut profile = existing.unwrap_or(AiProfile {
                id: provider.key().to_string(),
                name: provider.display_name().to_string(),
                provider: provider.clone(),
                model: model.to_string(),
                chat_naming_model: None,
                base_url: base_url.map(str::to_string),
                headers: Vec::new(),
                allow_private_hosts,
                reasoning_effort: None,
            });
            profile.id = provider.key().to_string();
            profile.name = provider.display_name().to_string();
            profile.provider = provider.clone();
            if profile.model.trim().is_empty() && !model.is_empty() {
                profile.model = model.to_string();
            }
            if profile.base_url.is_none() {
                profile.base_url = base_url.map(str::to_string);
            }
            profile
        })
        .collect();

    store.active_profile_id = active_provider
        .as_ref()
        .map(|provider| provider.key().to_string())
        .or_else(|| store.profiles.first().map(|profile| profile.id.clone()));
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{read_normalized_store, write_store, AI_STORE_FILE};

    fn temp_store_path() -> PathBuf {
        let root = std::env::temp_dir().join(format!("glyph-ai-store-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).expect("create temp dir");
        root.join(AI_STORE_FILE)
    }

    #[test]
    fn missing_store_is_created_with_defaults() {
        let path = temp_store_path();
        let store = read_normalized_store(&path).expect("read missing store");
        assert!(!store.profiles.is_empty());
        assert!(path.exists());
    }

    #[test]
    fn damaged_store_is_reported_and_left_unchanged() {
        let path = temp_store_path();
        let mut store = read_normalized_store(&path).expect("create store");
        store.profiles[0].model = "chosen-model".to_string();
        write_store(&path, &store).expect("write store");
        let mut damaged = std::fs::read(&path).expect("read store");
        damaged.pop();
        std::fs::write(&path, &damaged).expect("damage store");

        let error = read_normalized_store(&path)
            .err()
            .expect("expected damaged store error");

        assert!(error.contains(AI_STORE_FILE));
        assert_eq!(std::fs::read(&path).expect("reread store"), damaged);
    }

    #[test]
    fn normalized_store_is_not_rewritten() {
        let path = temp_store_path();
        let store = read_normalized_store(&path).expect("create store");
        let compact = serde_json::to_vec(&store).expect("serialize store");
        std::fs::write(&path, &compact).expect("write compact store");

        read_normalized_store(&path).expect("read normalized store");

        assert_eq!(std::fs::read(&path).expect("reread store"), compact);
    }
}

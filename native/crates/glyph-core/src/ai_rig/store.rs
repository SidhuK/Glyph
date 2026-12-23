use crate::Core;
use crate::{glyph_paths, private_file};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::{path::Path, path::PathBuf};

use super::types::{AiProfile, AiProviderKind};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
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

pub fn store_path(core: &Core) -> Result<PathBuf, String> {
    let dir = core.config_dir();
    Ok(dir.join("ai.json"))
}

pub fn store_path_for_space(core: &Core, space_root: Option<&Path>) -> Result<PathBuf, String> {
    match space_root {
        Some(root) => Ok(glyph_paths::ensure_glyph_app_dir(root)?.join("ai.json")),
        None => store_path(core),
    }
}

pub fn read_store(path: &Path) -> Result<AiStore, String> {
    private_file::read(path)
}

pub fn write_store(path: &Path, store: &AiStore) -> Result<(), String> {
    private_file::write(path, store)
}

pub fn read_with_default_profiles(path: &Path) -> Result<AiStore, String> {
    let stored = read_store(path)?;
    let mut store = stored.clone();
    ensure_default_profiles(&mut store);
    if store != stored {
        if let Err(error) = write_store(path, &store) {
            tracing::warn!(%error, "the default AI profiles were not saved");
        }
    }
    Ok(store)
}

fn ensure_default_profiles(store: &mut AiStore) {
    let active_provider = store.active_profile_id.as_deref().and_then(|active_id| {
        store
            .profiles
            .iter()
            .find(|profile| profile.id == active_id)
            .map(|profile| profile.provider)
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
                provider,
                model: model.to_string(),
                chat_naming_model: None,
                base_url: base_url.map(str::to_string),
                headers: Vec::new(),
                allow_private_hosts,
                reasoning_effort: None,
            });
            profile.id = provider.key().to_string();
            profile.name = provider.display_name().to_string();
            profile.provider = provider;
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

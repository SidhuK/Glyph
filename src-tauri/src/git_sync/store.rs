use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::glyph_paths::ensure_glyph_dir;
use crate::io_atomic;

use super::types::{GitSyncConfig, GitSyncConfigPatch, GitSyncStore, GIT_SYNC_STORE_VERSION};

const GIT_SYNC_STORE_FILE: &str = "git_sync.json";
const AUTO_PAUSE_FAILURE_THRESHOLD: u32 = 3;

fn store_path(space_root: &Path) -> Result<PathBuf, String> {
    Ok(ensure_glyph_dir(space_root)?.join(GIT_SYNC_STORE_FILE))
}

pub fn load_store(space_root: &Path) -> Result<Option<GitSyncConfig>, String> {
    let path = store_path(space_root)?;
    match std::fs::read(&path) {
        Ok(bytes) => {
            let mut store: GitSyncStore =
                serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
            if store.version > GIT_SYNC_STORE_VERSION {
                return Err(format!(
                    "unsupported git sync store version {} (max supported {})",
                    store.version, GIT_SYNC_STORE_VERSION
                ));
            }
            store.version = GIT_SYNC_STORE_VERSION;
            Ok(Some(store.config))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

pub fn save_store(space_root: &Path, config: &GitSyncConfig) -> Result<(), String> {
    let path = store_path(space_root)?;
    let store = GitSyncStore {
        version: GIT_SYNC_STORE_VERSION,
        config: config.clone(),
    };
    let bytes = serde_json::to_vec_pretty(&store).map_err(|error| error.to_string())?;
    io_atomic::write_atomic(&path, &bytes).map_err(|error| error.to_string())
}

pub fn load_config(space_root: &Path) -> Result<GitSyncConfig, String> {
    load_store(space_root)?.ok_or_else(|| "Git Sync is not configured for this space.".to_string())
}

pub fn update_store(
    space_root: &Path,
    store_lock: &Mutex<()>,
    change: impl FnOnce(&mut GitSyncConfig),
) -> Result<GitSyncConfig, String> {
    let _guard = store_lock
        .lock()
        .map_err(|_| "git sync store lock poisoned".to_string())?;
    let mut config = load_config(space_root)?;
    change(&mut config);
    save_store(space_root, &config)?;
    Ok(config)
}

pub fn apply_patch(config: &mut GitSyncConfig, patch: GitSyncConfigPatch) {
    if patch.enabled.is_some() || patch.paused.is_some() {
        config.auto_sync_prompted = true;
    } else if let Some(auto_sync_prompted) = patch.auto_sync_prompted {
        config.auto_sync_prompted = auto_sync_prompted;
    }
    if let Some(enabled) = patch.enabled {
        config.enabled = enabled;
    }
    if let Some(policy) = patch.conflict_policy {
        config.conflict_policy = policy;
    }
    if let Some(interval) = patch.interval_minutes {
        config.interval_minutes = interval.clamp(1, 24 * 60);
    }
    if let Some(inclusions) = patch.inclusions {
        config.inclusions = inclusions;
    }
    if let Some(paused) = patch.paused {
        config.paused = paused;
        config.consecutive_auto_sync_failures = 0;
    }
    if let Some(prompt_for_commit_message) = patch.prompt_for_commit_message {
        config.prompt_for_commit_message = prompt_for_commit_message;
    }
}

pub fn record_sync_started(config: &mut GitSyncConfig, now_ms: i64) {
    config.last_attempted_at_ms = Some(now_ms);
    config.last_error = None;
}

pub fn record_sync_success(config: &mut GitSyncConfig, now_ms: i64) {
    if config.consecutive_auto_sync_failures >= AUTO_PAUSE_FAILURE_THRESHOLD {
        config.paused = false;
    }
    config.last_success_at_ms = Some(now_ms);
    config.last_error = None;
    config.consecutive_auto_sync_failures = 0;
}

pub fn record_sync_failure(config: &mut GitSyncConfig, error: &str, is_auto: bool) {
    config.last_error = Some(error.to_string());
    if is_auto {
        config.consecutive_auto_sync_failures =
            config.consecutive_auto_sync_failures.saturating_add(1);
        if config.consecutive_auto_sync_failures >= AUTO_PAUSE_FAILURE_THRESHOLD {
            config.paused = true;
        }
    }
}

#[cfg(test)]
mod tests;

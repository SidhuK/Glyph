use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use super::store::read_json_or_default;
use crate::{glyph_paths, io_atomic};

const AI_SECRETS_FILE: &str = "ai_secrets.json";

fn secrets_path(space_root: &Path) -> Result<PathBuf, String> {
    let dir = glyph_paths::ensure_glyph_app_dir(space_root)?;
    Ok(dir.join(AI_SECRETS_FILE))
}

fn read_map(path: &Path) -> Result<HashMap<String, String>, String> {
    read_json_or_default(path, AI_SECRETS_FILE)
}

fn write_map(path: &Path, map: &HashMap<String, String>) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(map).map_err(|e| e.to_string())?;
    io_atomic::write_atomic(path, &bytes).map_err(|e| e.to_string())
}

pub fn secret_get(space_root: &Path, profile_id: &str) -> Result<Option<String>, String> {
    let path = secrets_path(space_root)?;
    let map = read_map(&path)?;
    Ok(map.get(profile_id).map(ToString::to_string))
}

pub fn secret_set(space_root: &Path, profile_id: &str, secret: &str) -> Result<(), String> {
    if secret.trim().is_empty() {
        return Err("empty secret".to_string());
    }
    let path = secrets_path(space_root)?;
    let mut map = read_map(&path)?;
    map.insert(profile_id.to_string(), secret.trim().to_string());
    write_map(&path, &map)
}

pub fn secret_clear(space_root: &Path, profile_id: &str) -> Result<(), String> {
    let path = secrets_path(space_root)?;
    let mut map = read_map(&path)?;
    map.remove(profile_id);
    write_map(&path, &map)
}

pub fn secret_status(space_root: &Path, profile_id: &str) -> Result<bool, String> {
    Ok(secret_get(space_root, profile_id)?.is_some())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{secret_clear, secret_get, secret_set, secrets_path, AI_SECRETS_FILE};

    fn temp_root() -> PathBuf {
        let root = std::env::temp_dir().join(format!("glyph-ai-secrets-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).expect("create temp dir");
        root
    }

    #[test]
    fn missing_file_has_no_secrets() {
        let root = temp_root();
        assert_eq!(secret_get(&root, "openai").expect("read secrets"), None);
    }

    #[test]
    fn damaged_file_is_reported_and_left_unchanged() {
        let root = temp_root();
        secret_set(&root, "openai", "sk-first").expect("save first key");
        secret_set(&root, "gemini", "sk-second").expect("save second key");
        let path = secrets_path(&root).expect("secrets path");
        let mut damaged = std::fs::read(&path).expect("read secrets");
        damaged.pop();
        std::fs::write(&path, &damaged).expect("damage secrets");

        let set_error = secret_set(&root, "anthropic", "sk-third").expect_err("set must fail");
        secret_clear(&root, "openai").expect_err("clear must fail");
        secret_get(&root, "openai").expect_err("get must fail");

        assert!(set_error.contains(AI_SECRETS_FILE));
        assert_eq!(std::fs::read(&path).expect("reread secrets"), damaged);
    }

    #[test]
    fn damaged_file_error_does_not_quote_keys() {
        let root = temp_root();
        let path = secrets_path(&root).expect("secrets path");
        std::fs::write(&path, br#""sk-private-value""#).expect("write secrets");

        let error = secret_get(&root, "openai").expect_err("expected damaged secrets error");

        assert!(!error.contains("sk-private-value"));
    }
}

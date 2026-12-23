use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use crate::{glyph_paths, private_file};

const AI_SECRETS_FILE: &str = "ai_secrets.json";

fn secrets_path(space_root: &Path) -> Result<PathBuf, String> {
    let dir = glyph_paths::ensure_glyph_app_dir(space_root)?;
    Ok(dir.join(AI_SECRETS_FILE))
}

pub fn secret_get(space_root: &Path, profile_id: &str) -> Result<Option<String>, String> {
    let path = secrets_path(space_root)?;
    let map = private_file::read::<HashMap<String, String>>(&path)?;
    Ok(map.get(profile_id).map(ToString::to_string))
}

pub fn secret_set(space_root: &Path, profile_id: &str, secret: &str) -> Result<(), String> {
    if secret.trim().is_empty() {
        return Err("empty secret".to_string());
    }
    let path = secrets_path(space_root)?;
    let mut map = private_file::read::<HashMap<String, String>>(&path)?;
    map.insert(profile_id.to_string(), secret.trim().to_string());
    private_file::write(&path, &map)
}

pub fn secret_clear(space_root: &Path, profile_id: &str) -> Result<(), String> {
    let path = secrets_path(space_root)?;
    let mut map = private_file::read::<HashMap<String, String>>(&path)?;
    map.remove(profile_id);
    private_file::write(&path, &map)
}

pub fn secret_status(space_root: &Path, profile_id: &str) -> Result<bool, String> {
    Ok(secret_get(space_root, profile_id)?.is_some())
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;

    use super::*;
    use crate::index::TempSpace;

    fn mode(path: &Path) -> u32 {
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn only_the_user_can_read_the_keys() {
        let space = TempSpace::new();
        secret_set(space.path(), "openai", "one").unwrap();
        let path = secrets_path(space.path()).unwrap();
        assert_eq!(mode(&path), 0o600);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(secret_get(space.path(), "openai"), Ok(Some("one".into())));
        assert_eq!(mode(&path), 0o600);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        secret_set(space.path(), "gemini", "two").unwrap();
        assert_eq!(mode(&path), 0o600);
    }

    #[test]
    fn a_damaged_file_is_set_aside_and_reported() {
        let space = TempSpace::new();
        let path = secrets_path(space.path()).unwrap();
        for (damage, kept) in [
            ("{\"openai\": \"on", "ai_secrets.damaged.json"),
            ("", "ai_secrets.damaged-2.json"),
        ] {
            std::fs::write(&path, damage).unwrap();
            let error = secret_set(space.path(), "gemini", "two").unwrap_err();
            assert!(error.contains(kept), "{error}");
            let kept = path.with_file_name(kept);
            assert_eq!(std::fs::read_to_string(&kept).unwrap(), damage);
            assert_eq!(mode(&kept), 0o600);
            secret_set(space.path(), "gemini", "two").unwrap();
        }
    }
}

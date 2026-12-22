use std::collections::HashSet;

use serde_json::Value;

use super::model::RecentFile;
use crate::events::CoreEvent;
use crate::rel_path::is_same_or_inside;
use crate::Core;

pub(super) const CURRENT_SPACE_PATH: &str = "space.currentPath";
pub(super) const RECENT_SPACES: &str = "space.recent";
pub(super) const RECENT_FILES: &str = "files.recent";
const LAST_UPDATE_CHECK: &str = "updates.lastCheckedAt";
const MAX_RECENT_FILES: usize = 20;
const MAX_REGISTERED_SPACES: usize = 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecentFileChange {
    Remove {
        path: String,
        recursive: bool,
    },
    Rename {
        from: String,
        to: String,
        recursive: bool,
    },
}

pub(super) fn recent_files_from(value: Option<&Value>) -> Vec<RecentFile> {
    fn read(item: &Value) -> Option<RecentFile> {
        Some(RecentFile {
            path: item.get("path")?.as_str()?.to_string(),
            space_path: item.get("spacePath")?.as_str()?.to_string(),
            opened_at: item.get("openedAt")?.as_f64()? as i64,
        })
    }
    value
        .and_then(Value::as_array)
        .and_then(|items| items.iter().map(read).collect())
        .unwrap_or_default()
}

pub fn recent_files_list(core: &Core) -> Vec<RecentFile> {
    recent_files_from(core.settings().get(RECENT_FILES).as_ref())
}

fn update_recent_files(
    core: &Core,
    change: impl FnOnce(&mut Vec<RecentFile>),
) -> Result<(), String> {
    core.settings().update(|entries| {
        let mut files = recent_files_from(entries.get(RECENT_FILES));
        change(&mut files);
        let json = serde_json::to_value(files).map_err(|error| error.to_string())?;
        entries.insert(RECENT_FILES.to_string(), json);
        Ok(())
    })
}

pub fn recent_file_add(core: &Core, path: &str, space_path: &str) -> Result<(), String> {
    let opened_at = chrono::Utc::now().timestamp_millis();
    update_recent_files(core, |files| {
        files.retain(|file| file.path != path || file.space_path != space_path);
        files.insert(
            0,
            RecentFile {
                path: path.to_string(),
                space_path: space_path.to_string(),
                opened_at,
            },
        );
        files.truncate(MAX_RECENT_FILES);
    })
}

pub fn recent_files_apply_change(
    core: &Core,
    space_path: &str,
    change: &RecentFileChange,
) -> Result<(), String> {
    let (target, recursive) = match change {
        RecentFileChange::Remove { path, recursive } => (path, *recursive),
        RecentFileChange::Rename {
            from, recursive, ..
        } => (from, *recursive),
    };
    let matches = |file: &RecentFile| {
        file.space_path == space_path
            && (file.path == *target || (recursive && is_same_or_inside(&file.path, target)))
    };
    if target.is_empty() || !recent_files_list(core).iter().any(matches) {
        return Ok(());
    }
    update_recent_files(core, |files| match change {
        RecentFileChange::Remove { .. } => files.retain(|file| !matches(file)),
        RecentFileChange::Rename { to, .. } => {
            for file in files.iter_mut().filter(|file| matches(file)) {
                file.path = format!("{to}{}", &file.path[target.len()..]);
            }
            let mut seen = HashSet::new();
            files.retain(|file| seen.insert((file.space_path.clone(), file.path.clone())));
        }
    })
}

fn registered_spaces_from(value: Option<&Value>) -> Vec<String> {
    let mut spaces: Vec<String> = Vec::new();
    for path in value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|path| !path.is_empty())
    {
        if !spaces.iter().any(|known| known == path) {
            spaces.push(path.to_string());
        }
    }
    let overflow = spaces.len().saturating_sub(MAX_REGISTERED_SPACES);
    spaces.split_off(overflow)
}

pub fn registered_spaces_list(core: &Core) -> Vec<String> {
    registered_spaces_from(core.settings().get(RECENT_SPACES).as_ref())
}

pub fn registered_space_set_current(core: &Core, path: &str) -> Result<(), String> {
    core.settings().update(|entries| {
        let mut spaces = registered_spaces_from(entries.get(RECENT_SPACES));
        if !spaces.iter().any(|known| known == path) {
            let overflow = (spaces.len() + 1).saturating_sub(MAX_REGISTERED_SPACES);
            spaces.drain(..overflow);
            spaces.push(path.to_string());
        }
        entries.insert(CURRENT_SPACE_PATH.to_string(), path.into());
        entries.insert(RECENT_SPACES.to_string(), spaces.into());
        Ok(())
    })?;
    core.emit(CoreEvent::SpaceRegistryUpdated);
    Ok(())
}

pub fn registered_space_remove(core: &Core, path: &str) -> Result<(), String> {
    core.settings().update(|entries| {
        let mut spaces = registered_spaces_from(entries.get(RECENT_SPACES));
        spaces.retain(|known| known != path);
        entries.insert(RECENT_SPACES.to_string(), spaces.into());
        Ok(())
    })?;
    core.emit(CoreEvent::SpaceRegistryUpdated);
    Ok(())
}

pub fn space_display_name(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    normalized
        .split('/')
        .rfind(|part| !part.is_empty())
        .unwrap_or(path)
        .to_string()
}

pub fn last_update_check(core: &Core) -> Option<i64> {
    core.settings()
        .get(LAST_UPDATE_CHECK)
        .and_then(|value| value.as_f64())
        .map(|millis| millis as i64)
}

pub fn last_update_check_set(core: &Core, millis: Option<i64>) -> Result<(), String> {
    core.settings().update(|entries| {
        match millis.filter(|millis| *millis > 0) {
            Some(millis) => entries.insert(LAST_UPDATE_CHECK.to_string(), millis.into()),
            None => entries.remove(LAST_UPDATE_CHECK),
        };
        Ok(())
    })
}

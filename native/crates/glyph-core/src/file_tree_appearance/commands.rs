use crate::Core;
use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::space_fs::helpers::deny_hidden_rel_path;

use super::store::{load_store, save_store};
use super::types::FileTreeAppearance;
use crate::paths::{rewrite_entry_path, should_remove_entry};

pub fn file_tree_appearance_list(
    core: &Core,
    window: &str,
) -> Result<BTreeMap<String, FileTreeAppearance>, String> {
    let root = core.space().root_for_window(window)?;
    Ok(load_store(&root)?.entries)
}

pub fn file_tree_appearance_set(
    core: &Core,
    window: &str,
    path: String,
    color: Option<String>,
    icon: Option<String>,
) -> Result<Option<FileTreeAppearance>, String> {
    let root = core.space().root_for_window(window)?;
    let appearance_mutex = core.space().file_tree_appearance_mutex();
    let rel = PathBuf::from(&path);
    if rel.as_os_str().is_empty() {
        return Err("path is required".to_string());
    }
    deny_hidden_rel_path(&rel)?;
    let _guard = appearance_mutex
        .lock()
        .map_err(|_| "file tree appearance mutex poisoned".to_string())?;
    let mut store = load_store(&root)?;
    let next = FileTreeAppearance { color, icon }.normalized();
    match next.clone() {
        Some(appearance) => {
            store.entries.insert(path, appearance);
        }
        None => {
            store.entries.remove(&path);
        }
    }
    save_store(&root, &store)?;
    Ok(next)
}

pub fn file_tree_appearance_rename_path(
    core: &Core,
    window: &str,
    from_path: String,
    to_path: String,
) -> Result<(), String> {
    let root = core.space().root_for_window(window)?;
    let appearance_mutex = core.space().file_tree_appearance_mutex();
    let from_rel = PathBuf::from(&from_path);
    let to_rel = PathBuf::from(&to_path);
    if from_rel.as_os_str().is_empty() || to_rel.as_os_str().is_empty() {
        return Err("both source and destination paths are required".to_string());
    }
    deny_hidden_rel_path(&from_rel)?;
    deny_hidden_rel_path(&to_rel)?;
    let _guard = appearance_mutex
        .lock()
        .map_err(|_| "file tree appearance mutex poisoned".to_string())?;
    let mut store = load_store(&root)?;
    store.entries = store
        .entries
        .into_iter()
        .map(
            |(path, appearance)| match rewrite_entry_path(&path, &from_path, &to_path) {
                Some(next_path) => (next_path, appearance),
                None => (path, appearance),
            },
        )
        .collect();
    save_store(&root, &store)
}

pub fn file_tree_appearance_delete_path(
    core: &Core,
    window: &str,
    path: String,
) -> Result<(), String> {
    let root = core.space().root_for_window(window)?;
    let appearance_mutex = core.space().file_tree_appearance_mutex();
    let rel = PathBuf::from(&path);
    if rel.as_os_str().is_empty() {
        return Err("path is required".to_string());
    }
    deny_hidden_rel_path(&rel)?;
    let _guard = appearance_mutex
        .lock()
        .map_err(|_| "file tree appearance mutex poisoned".to_string())?;
    let mut store = load_store(&root)?;
    store
        .entries
        .retain(|entry_path, _| !should_remove_entry(entry_path, &path));
    save_store(&root, &store)
}

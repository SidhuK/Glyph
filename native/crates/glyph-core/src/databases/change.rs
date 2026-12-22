use std::path::Path;

use super::commands::{
    database_name_exists, normalize_database_name, normalize_database_source,
    normalize_new_note_folder, prune_unsupported_database_view_layouts,
};
use super::query::load_database_document;
use super::store::{load_store, save_store};
use super::types::{DatabaseDefinition, DatabaseDocument, DatabaseStore};
use crate::Core;

pub fn databases_change(
    core: &Core,
    window: &str,
    database_id: &str,
    change: impl FnOnce(&mut DatabaseDefinition),
) -> Result<DatabaseDocument, String> {
    let root = core.space().root_for_window(window)?;
    let db_store_mutex = core.space().db_store_mutex();
    let _guard = db_store_mutex
        .lock()
        .map_err(|_| "database store mutex poisoned".to_string())?;
    let mut store = load_store(&root)?;
    let index = database_index(&store, database_id)?;
    let mut next = store.databases[index].clone();
    change(&mut next);
    if next == store.databases[index] {
        return load_database_document(&root, &next);
    }
    replace_database(&root, &mut store, index, next)
}

pub(super) fn database_index(store: &DatabaseStore, database_id: &str) -> Result<usize, String> {
    store
        .databases
        .iter()
        .position(|entry| entry.id == database_id)
        .ok_or_else(|| "database not found".to_string())
}

pub(super) fn replace_database(
    root: &Path,
    store: &mut DatabaseStore,
    index: usize,
    mut next: DatabaseDefinition,
) -> Result<DatabaseDocument, String> {
    next.name = normalize_database_name(&next.name)?;
    if database_name_exists(&store.databases, &next.name, Some(&next.id)) {
        return Err("collection name already exists".to_string());
    }
    next.pinned = store.databases[index].pinned;
    next.source = normalize_database_source(root, next.source)?;
    next.new_note.folder = if next.source.kind == "folder" {
        next.source.value.clone()
    } else {
        normalize_new_note_folder(root, &next.new_note.folder)?
    };
    prune_unsupported_database_view_layouts(&mut next);
    next.updated_at = chrono::Utc::now().to_rfc3339();
    store.databases[index] = next.clone();
    save_store(root, store)?;
    load_database_document(root, &next)
}

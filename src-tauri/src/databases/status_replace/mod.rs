use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State, WebviewWindow};

use crate::note_mutation::{CommitCtx, SpaceChange, CHANGED_EVENT};
use crate::notes::archive::NoteBatchFailure;
use crate::notes::properties::is_status_key;
use crate::space::SpaceState;

use super::sort_rank::status_id;
use super::store::{load_store, save_store};

mod notes;
mod views;

use notes::{indexed_status_notes, rewrite_note_statuses, NoteStatusUndo};
use views::{
    replace_database_statuses, restore_database, views_keeping_status, DatabaseStatusUndo,
};

type Replacements = BTreeMap<String, String>;

const INDEX_FAILED: &str = "Saved, but the index could not be updated";

#[derive(Serialize)]
pub struct StatusUsage {
    status_id: String,
    note_paths: Vec<String>,
    kept_views: Vec<String>,
}

#[derive(Serialize, Deserialize)]
pub struct StatusReplaceUndo {
    notes: Vec<NoteStatusUndo>,
    databases: Vec<DatabaseStatusUndo>,
}

#[derive(Serialize)]
pub struct StatusReplaceResult {
    failures: Vec<NoteBatchFailure>,
    undo: StatusReplaceUndo,
}

#[derive(Serialize)]
pub struct StatusRestoreResult {
    restored_count: usize,
    failures: Vec<NoteBatchFailure>,
    kept_collections: Vec<String>,
}

fn status_usage(root: &Path, status_ids: Vec<String>) -> Result<Vec<StatusUsage>, String> {
    let store = load_store(root)?;
    let mut paths_by_status = indexed_status_notes(root)?;
    Ok(status_ids
        .into_iter()
        .filter_map(|id| {
            let note_paths = paths_by_status.remove(&id)?;
            Some(StatusUsage {
                kept_views: views_keeping_status(&store.databases, &id),
                note_paths: note_paths.into_iter().collect(),
                status_id: id,
            })
        })
        .collect())
}

fn replace_statuses(
    ctx: &CommitCtx<'_>,
    replacements: &Replacements,
    paths: Vec<String>,
) -> Result<(StatusReplaceResult, Vec<SpaceChange>), String> {
    let mut store = load_store(ctx.root)?;
    let mut databases = Vec::new();
    for database in &mut store.databases {
        databases.extend(replace_database_statuses(database, replacements)?);
    }
    if !databases.is_empty() {
        save_store(ctx.root, &store)?;
    }

    let mut notes = Vec::new();
    let mut failures = Vec::new();
    let mut changes = Vec::new();
    for path in paths {
        let rewritten = rewrite_note_statuses(ctx, &path, |key, value| {
            let id = is_status_key(key).then(|| status_id(value))??;
            replacements.get(&id).cloned()
        });
        match rewritten {
            Ok(Some((committed, undo))) => {
                changes.push(committed.change);
                notes.push(undo);
                if committed.index_failed {
                    failures.push(NoteBatchFailure {
                        path,
                        error: INDEX_FAILED.to_string(),
                    });
                }
            }
            Ok(None) => {}
            Err(error) => failures.push(NoteBatchFailure { path, error }),
        }
    }
    let undo = StatusReplaceUndo { notes, databases };
    Ok((StatusReplaceResult { failures, undo }, changes))
}

fn restore_statuses(
    ctx: &CommitCtx<'_>,
    undo: StatusReplaceUndo,
) -> Result<(StatusRestoreResult, Vec<SpaceChange>), String> {
    let mut kept_collections = Vec::new();
    if !undo.databases.is_empty() {
        let mut store = load_store(ctx.root)?;
        for database in undo.databases {
            kept_collections.extend(restore_database(&mut store.databases, database));
        }
        save_store(ctx.root, &store)?;
    }

    let mut failures = Vec::new();
    let mut changes = Vec::new();
    for NoteStatusUndo { path, fields } in undo.notes {
        let restored = rewrite_note_statuses(ctx, &path, |key, value| {
            fields
                .iter()
                .find(|field| field.key == key && field.replacement == value)
                .map(|field| field.previous.clone())
        });
        match restored {
            Ok(Some((committed, _))) => {
                changes.push(committed.change);
                if committed.index_failed {
                    failures.push(NoteBatchFailure {
                        path,
                        error: INDEX_FAILED.to_string(),
                    });
                }
            }
            Ok(None) => {}
            Err(error) => failures.push(NoteBatchFailure { path, error }),
        }
    }
    let result = StatusRestoreResult {
        restored_count: changes.len(),
        failures,
        kept_collections,
    };
    Ok((result, changes))
}

async fn run_locked<T: Send + 'static>(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    expected_space: String,
    work: impl FnOnce(&CommitCtx<'_>) -> Result<(T, Vec<SpaceChange>), String> + Send + 'static,
) -> Result<T, String> {
    let root = state.root_for_window(&window)?;
    if root.to_string_lossy() != expected_space {
        return Err("Space changed before updating statuses".to_string());
    }
    let recent = state.recent_local_changes_for_window(window.label());
    let db_store_mutex = state.db_store_mutex();
    let note_mutation_mutex = state.note_mutation_mutex();
    let space_path = expected_space.clone();
    let (result, changes) = tauri::async_runtime::spawn_blocking(move || {
        let _store_guard = db_store_mutex
            .lock()
            .map_err(|_| "database store mutex poisoned".to_string())?;
        let _note_guard = note_mutation_mutex
            .lock()
            .map_err(|_| "note mutation mutex poisoned".to_string())?;
        work(&CommitCtx {
            root: &root,
            recent: &recent,
            space_path: &space_path,
        })
    })
    .await
    .map_err(|e| e.to_string())??;
    if !changes.is_empty() {
        let _ = app.emit(CHANGED_EVENT, SpaceChange::batch(expected_space, changes));
    }
    Ok(result)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn databases_status_usage(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    status_ids: Vec<String>,
) -> Result<Vec<StatusUsage>, String> {
    let root = state.root_for_window(&window)?;
    tauri::async_runtime::spawn_blocking(move || status_usage(&root, status_ids))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn databases_replace_statuses(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    replacements: BTreeMap<String, String>,
    paths: Vec<String>,
    expected_space: String,
) -> Result<StatusReplaceResult, String> {
    run_locked(app, window, state, expected_space, move |ctx| {
        replace_statuses(ctx, &replacements, paths)
    })
    .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn databases_restore_statuses(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    undo: StatusReplaceUndo,
    expected_space: String,
) -> Result<StatusRestoreResult, String> {
    run_locked(app, window, state, expected_space, move |ctx| {
        restore_statuses(ctx, undo)
    })
    .await
}

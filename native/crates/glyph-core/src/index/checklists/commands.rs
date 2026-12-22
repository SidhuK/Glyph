use crate::Core;
use std::path::{Path, PathBuf};

use crate::index::open_db;
use crate::note_mutation::{emit_changed, CommitCtx, SpaceChange};
use crate::space::SpaceState;

use super::api::{
    TaskCreateRequest, TaskCreateResult, TaskNoteWriteResult, TaskQueryRequest, TaskRecord,
    TaskUpdateBatchRequest,
};
use super::disk::{create_on_disk, update_on_disk, Written};
use super::query::query_tasks;

fn root_for_space(state: &SpaceState, window: &str, space_path: &str) -> Result<PathBuf, String> {
    let root = state.root_for_window(window)?;
    if root != Path::new(space_path) {
        return Err("Space changed before updating the task".to_string());
    }
    Ok(root)
}

pub fn tasks_query(
    core: &Core,
    window: &str,
    request: TaskQueryRequest,
) -> Result<Vec<TaskRecord>, String> {
    let root = root_for_space(core.space(), window, &request.space_path)?;
    let conn = open_db(&root)?;
    query_tasks(&conn, &request)
}

fn write_tasks<T, F>(core: &Core, window: &str, space_path: &str, write: F) -> Result<T, String>
where
    F: FnOnce(&CommitCtx<'_>) -> Result<Written<T>, String>,
{
    let root = root_for_space(core.space(), window, space_path)?;
    let space_path = root.to_string_lossy().into_owned();
    let window_label = window.to_string();
    let recent = core.space().recent_local_changes_for_window(&window_label);
    let note_mutation_mutex = core.space().note_mutation_mutex();
    let emitted_space = space_path.clone();
    let (result, mut changes) = {
        let _guard = note_mutation_mutex
            .lock()
            .map_err(|_| "note mutation mutex poisoned".to_string())?;
        let ctx = CommitCtx {
            root: &root,
            recent: &recent,
            space_path: &space_path,
        };
        write(&ctx)?
    };
    let change = match changes.len() {
        0 => None,
        1 => changes.pop(),
        _ => Some(SpaceChange::batch(emitted_space, changes)),
    };
    if let Some(change) = change {
        emit_changed(core, &window_label, &change);
    }
    Ok(result)
}

pub fn tasks_update_batch(
    core: &Core,
    window: &str,
    request: TaskUpdateBatchRequest,
) -> Result<Vec<TaskNoteWriteResult>, String> {
    let space_path = request.space_path.clone();
    write_tasks(core, window, &space_path, move |ctx| {
        update_on_disk(ctx, &request)
    })
}

pub fn tasks_create(
    core: &Core,
    window: &str,
    request: TaskCreateRequest,
) -> Result<TaskCreateResult, String> {
    let space_path = request.space_path.clone();
    write_tasks(core, window, &space_path, move |ctx| {
        create_on_disk(ctx, &request)
    })
}

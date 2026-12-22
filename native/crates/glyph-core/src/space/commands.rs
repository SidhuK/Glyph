use crate::Core;
use std::path::PathBuf;

use crate::events::CoreEvent;
use crate::index::db::reset_schema_cache;
use crate::note_mutation::{emit_changed, SpaceChange};

use super::helpers::{canonicalize_dir, create_or_open_impl, SpaceInfo};
use super::state::SpaceState;
use super::watcher::create_notes_watcher;

fn emit_welcome_note_created(
    core: &Core,
    window: &str,
    info: &SpaceInfo,
    welcome_note_created: bool,
) {
    let Some(rel_path) = welcome_note_created
        .then(|| info.welcome_note_path.clone())
        .flatten()
    else {
        return;
    };
    emit_changed(core, window, &SpaceChange::create(&info.root, rel_path));
}

fn install_window_session(
    core: Core,
    state: &SpaceState,
    window_label: String,
    root: PathBuf,
) -> Result<(), String> {
    let recent_local_changes = state.new_recent_local_changes();
    let watcher = create_notes_watcher(
        core,
        root.clone(),
        window_label.clone(),
        recent_local_changes.clone(),
        state.note_mutation_mutex(),
    )?;
    state.set_window_session(window_label, root, watcher, recent_local_changes)
}

fn emit_session(core: &Core, window: &str) {
    core.emit(CoreEvent::SpaceSession {
        window: window.to_string(),
        root: space_get_current(core, window),
    });
}

pub fn space_create(core: &Core, window: &str, path: String) -> Result<SpaceInfo, String> {
    let root = PathBuf::from(path);
    let (info, welcome_note_created) = {
        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        let root = canonicalize_dir(&root)?;
        create_or_open_impl(&root)?
    };

    reset_schema_cache();
    install_window_session(
        core.clone(),
        core.space(),
        window.to_string(),
        PathBuf::from(&info.root),
    )?;
    emit_welcome_note_created(core, window, &info, welcome_note_created);
    emit_session(core, window);
    Ok(info)
}

pub fn space_open(core: &Core, window: &str, path: String) -> Result<SpaceInfo, String> {
    let root = PathBuf::from(path);
    let (info, welcome_note_created) = {
        let root = canonicalize_dir(&root)?;
        create_or_open_impl(&root)?
    };

    reset_schema_cache();
    install_window_session(
        core.clone(),
        core.space(),
        window.to_string(),
        PathBuf::from(&info.root),
    )?;
    emit_welcome_note_created(core, window, &info, welcome_note_created);
    emit_session(core, window);
    Ok(info)
}

pub fn space_get_current(core: &Core, window: &str) -> Option<String> {
    core.space()
        .root_for_window(window)
        .ok()
        .map(|path| path.to_string_lossy().to_string())
}

pub fn space_get_current_info(core: &Core, window: &str) -> Result<Option<SpaceInfo>, String> {
    let Ok(root) = core.space().root_for_window(window) else {
        return Ok(None);
    };
    let (info, welcome_note_created) = create_or_open_impl(&root)?;
    emit_welcome_note_created(core, window, &info, welcome_note_created);
    Ok(Some(info))
}

pub fn space_close(core: &Core, window: &str) -> Result<(), String> {
    core.space().remove_window_session(window)?;
    reset_schema_cache();
    emit_session(core, window);
    Ok(())
}

pub mod scan;

use crate::Core;
use std::{collections::HashMap, path::Path};

use serde::Serialize;

use crate::note_mutation::{emit_changed, SpaceChange};
use crate::paths;
use crate::space::state::mark_recent_local_change;

use super::trash::move_path_to_trash;
use scan::{AttachmentEntry, AttachmentScan};

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AttachmentTrashSkip {
    Missing { path: String },
    Referenced { path: String },
    Failed { path: String, message: String },
}

#[derive(Clone, Debug, Serialize)]
pub struct AttachmentTrashResult {
    pub trashed: Vec<String>,
    pub skipped: Vec<AttachmentTrashSkip>,
}

pub fn space_scan_attachments(core: &Core, window: &str) -> Result<AttachmentScan, String> {
    let root = core.space().root_for_window(window)?;
    scan::scan_attachments(&root)
}

pub fn space_trash_unused_attachments(
    core: &Core,
    window: &str,
    rel_paths: Vec<String>,
) -> Result<AttachmentTrashResult, String> {
    let root = core.space().root_for_window(window)?;
    let space_path = root.to_string_lossy().to_string();
    let window_label = window.to_string();
    let recent_local_changes = core.space().recent_local_changes_for_window(window);
    let note_mutation_mutex = core.space().note_mutation_mutex();
    let result = {
        let _guard = note_mutation_mutex
            .lock()
            .map_err(|_| "note mutation mutex poisoned".to_string())?;
        let current: HashMap<String, AttachmentEntry> = scan::scan_attachments(&root)?
            .attachments
            .into_iter()
            .map(|entry| (entry.rel_path.clone(), entry))
            .collect();
        let mut result = AttachmentTrashResult {
            trashed: Vec::new(),
            skipped: Vec::new(),
        };
        for path in rel_paths {
            let Some(entry) = current.get(&path) else {
                result.skipped.push(AttachmentTrashSkip::Missing { path });
                continue;
            };
            if !entry.referenced_by.is_empty() {
                result
                    .skipped
                    .push(AttachmentTrashSkip::Referenced { path });
                continue;
            }
            match paths::join_under(&root, Path::new(&path))
                .and_then(|abs| move_path_to_trash(&abs))
            {
                Ok(()) => {
                    mark_recent_local_change(&recent_local_changes, &path);
                    result.trashed.push(path);
                }
                Err(message) => {
                    tracing::warn!(%path, %message, "failed to trash unused attachment");
                    result
                        .skipped
                        .push(AttachmentTrashSkip::Failed { path, message });
                }
            }
        }
        result
    };
    if !result.trashed.is_empty() {
        let changes = result
            .trashed
            .iter()
            .map(|path| SpaceChange::remove(space_path.clone(), path.clone(), false))
            .collect();
        emit_changed(
            core,
            &window_label,
            &SpaceChange::batch(space_path, changes),
        );
    }
    Ok(result)
}

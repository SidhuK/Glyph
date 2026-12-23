use crate::Core;
use std::path::{Path, PathBuf};

use crate::note_mutation::{emit_changed, replace_unchanged, SpaceChange};
use crate::paths;
use crate::space::state::mark_recent_local_change;

use super::super::helpers::{deny_hidden_rel_path, etag_for, file_mtime_ms};
use super::super::types::TextFileWriteResult;

fn checked_pdf_rel(path: &str) -> Result<PathBuf, String> {
    let rel = PathBuf::from(path);
    deny_hidden_rel_path(&rel)?;
    let is_pdf = rel
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"));
    if !is_pdf {
        return Err(format!("not a PDF: {path}"));
    }
    Ok(rel)
}

fn write_pdf_under_root(
    root: &Path,
    rel: &Path,
    bytes: &[u8],
    base_etag: &str,
) -> Result<TextFileWriteResult, String> {
    let abs = paths::join_under(root, rel)?;
    let mtime_ms = file_mtime_ms(&abs);
    let current = std::fs::read(&abs).map_err(|e| e.to_string())?;
    if etag_for(&current) != base_etag {
        return Err("conflict: on-disk file changed since it was opened".to_string());
    }
    if !bytes.starts_with(b"%PDF-") {
        return Err("refusing to write data that is not a PDF".to_string());
    }
    Ok(TextFileWriteResult {
        etag: etag_for(bytes),
        mtime_ms: replace_unchanged(&abs, bytes, Some(mtime_ms))?,
    })
}

pub fn space_read_pdf(core: &Core, window: &str, path: String) -> Result<Vec<u8>, String> {
    let root = core.space().root_for_window(window)?;
    let rel = checked_pdf_rel(&path)?;
    let abs = paths::join_under(&root, &rel)?;
    std::fs::read(&abs).map_err(|e| e.to_string())
}

pub fn space_write_pdf(
    core: &Core,
    window: &str,
    path: String,
    bytes: &[u8],
    base_etag: String,
) -> Result<TextFileWriteResult, String> {
    let root = core.space().root_for_window(window)?;
    let space_path = root.to_string_lossy().to_string();
    let recent_local_changes = core.space().recent_local_changes_for_window(window);
    let rel = checked_pdf_rel(&path)?;
    let rel_path = rel.to_string_lossy().into_owned();
    let note_mutation_mutex = core.space().note_mutation_mutex();
    let result = {
        let _guard = note_mutation_mutex
            .lock()
            .map_err(|_| "note mutation mutex poisoned".to_string())?;
        let result = write_pdf_under_root(&root, &rel, bytes, &base_etag)?;
        mark_recent_local_change(&recent_local_changes, &rel.to_string_lossy());
        result
    };
    emit_changed(core, window, &SpaceChange::content(space_path, rel_path));
    Ok(result)
}

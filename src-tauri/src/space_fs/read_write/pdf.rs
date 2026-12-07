use std::path::{Path, PathBuf};
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::{State, WebviewWindow};

use crate::note_mutation::{emit_changed, SpaceChange};
use crate::space::state::mark_recent_local_change;
use crate::space_asset_protocol::percent_decode_utf8;
use crate::{io_atomic, paths, space::SpaceState};

use super::super::helpers::{deny_hidden_rel_path, etag_for, file_mtime_ms};
use super::super::types::TextFileWriteResult;

const PATH_HEADER: &str = "x-glyph-path";
const BASE_ETAG_HEADER: &str = "x-glyph-base-etag";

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

fn header<'a>(request: &'a Request<'_>, name: &str) -> Result<&'a str, String> {
    request
        .headers()
        .get(name)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| format!("missing {name} header"))
}

fn write_pdf_under_root(
    root: &Path,
    rel: &Path,
    bytes: &[u8],
    base_etag: &str,
) -> Result<TextFileWriteResult, String> {
    let abs = paths::join_under(root, rel)?;
    let current = std::fs::read(&abs).map_err(|e| e.to_string())?;
    if etag_for(&current) != base_etag {
        return Err("conflict: on-disk file changed since it was opened".to_string());
    }
    if !bytes.starts_with(b"%PDF-") {
        return Err("refusing to write data that is not a PDF".to_string());
    }
    io_atomic::write_atomic(&abs, bytes).map_err(|e| e.to_string())?;
    Ok(TextFileWriteResult {
        etag: etag_for(bytes),
        mtime_ms: file_mtime_ms(&abs),
    })
}

#[tauri::command]
pub async fn space_read_pdf(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    path: String,
) -> Result<Response, String> {
    let root = state.root_for_window(&window)?;
    tauri::async_runtime::spawn_blocking(move || -> Result<Response, String> {
        let rel = checked_pdf_rel(&path)?;
        let abs = paths::join_under(&root, &rel)?;
        let bytes = std::fs::read(&abs).map_err(|e| e.to_string())?;
        Ok(Response::new(bytes))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn space_write_pdf(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    request: Request<'_>,
) -> Result<TextFileWriteResult, String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("expected raw PDF bytes".to_string());
    };
    let bytes = bytes.clone();
    let path = percent_decode_utf8(header(&request, PATH_HEADER)?)
        .ok_or_else(|| "invalid path header".to_string())?;
    let base_etag = header(&request, BASE_ETAG_HEADER)?.to_string();
    let root = state.root_for_window(&window)?;
    let space_path = root.to_string_lossy().to_string();
    let recent_local_changes = state.recent_local_changes_for_window(window.label());
    let rel = checked_pdf_rel(&path)?;
    let rel_path = rel.to_string_lossy().into_owned();
    let note_mutation_mutex = state.note_mutation_mutex();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let _guard = note_mutation_mutex
            .lock()
            .map_err(|_| "note mutation mutex poisoned".to_string())?;
        let result = write_pdf_under_root(&root, &rel, &bytes, &base_etag)?;
        mark_recent_local_change(&recent_local_changes, &rel.to_string_lossy());
        Ok::<_, String>(result)
    })
    .await
    .map_err(|e| e.to_string())??;
    emit_changed(
        &app,
        window.label(),
        &SpaceChange::content(space_path, rel_path),
    );
    Ok(result)
}


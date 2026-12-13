use std::{
    io::Read,
    path::{Path, PathBuf},
};
use tauri::{State, WebviewWindow};

use crate::{paths, space::SpaceState};

use super::super::helpers::deny_hidden_rel_path;
use super::super::types::{TextFilePreviewDoc, TextFilePreviewDocBatch};

const TEXT_PREVIEW_DEFAULT_MAX_BYTES: u64 = 1_048_576;
const TEXT_PREVIEW_MAX_BYTES_CAP: u64 = 5_242_880;
// Callers must chunk above this bound (tall viewports / zoom can exceed it).
const TEXT_PREVIEW_BATCH_MAX_PATHS: usize = 100;
// Cap total requested preview bytes (paths × effective per-path max) before reads.
const TEXT_PREVIEW_BATCH_MAX_TOTAL_BYTES: u64 =
    TEXT_PREVIEW_BATCH_MAX_PATHS as u64 * TEXT_PREVIEW_DEFAULT_MAX_BYTES;

fn read_text_preview(
    root: &Path,
    path: &str,
    max_bytes: Option<u32>,
) -> Result<TextFilePreviewDoc, String> {
    let rel = PathBuf::from(path);
    deny_hidden_rel_path(&rel)?;
    let abs = paths::join_under(root, &rel)?;
    let file = match std::fs::File::open(&abs) {
        Ok(file) => file,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Err("path does not exist".to_string());
        }
        Err(err) => return Err(err.to_string()),
    };
    let metadata = file.metadata().map_err(|e| e.to_string())?;
    if !metadata.is_file() {
        return Err("path is not a file".to_string());
    }
    let total_bytes = metadata.len();
    let mtime_ms = metadata
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let requested = max_bytes
        .map(|value| value as u64)
        .unwrap_or(TEXT_PREVIEW_DEFAULT_MAX_BYTES);
    let max = requested.clamp(1, TEXT_PREVIEW_MAX_BYTES_CAP);

    let initial_cap = total_bytes.min(max + 1) as usize;
    let mut bytes = Vec::with_capacity(initial_cap);
    file.take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let truncated = bytes.len() as u64 > max;
    if truncated {
        bytes.truncate(max as usize);
    }
    let bytes_read = bytes.len() as u64;
    let text = match String::from_utf8(bytes) {
        Ok(valid) => valid,
        Err(err) => String::from_utf8_lossy(err.as_bytes()).into_owned(),
    };

    Ok(TextFilePreviewDoc {
        rel_path: rel.to_string_lossy().to_string(),
        text,
        mtime_ms,
        truncated,
        bytes_read,
        total_bytes,
    })
}

#[tauri::command(rename_all = "snake_case")]
pub async fn space_read_text_preview(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    path: String,
    max_bytes: Option<u32>,
) -> Result<TextFilePreviewDoc, String> {
    let root = state.root_for_window(&window)?;
    tauri::async_runtime::spawn_blocking(move || read_text_preview(&root, &path, max_bytes))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn space_read_text_previews_batch(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    paths: Vec<String>,
    max_bytes: Option<u32>,
) -> Result<Vec<TextFilePreviewDocBatch>, String> {
    if paths.len() > TEXT_PREVIEW_BATCH_MAX_PATHS {
        return Err(format!(
            "too many preview paths (maximum {TEXT_PREVIEW_BATCH_MAX_PATHS})"
        ));
    }

    let per_path_max = max_bytes
        .map(|value| value as u64)
        .unwrap_or(TEXT_PREVIEW_DEFAULT_MAX_BYTES)
        .clamp(1, TEXT_PREVIEW_MAX_BYTES_CAP);
    let aggregate_budget = per_path_max.saturating_mul(paths.len() as u64);
    if aggregate_budget > TEXT_PREVIEW_BATCH_MAX_TOTAL_BYTES {
        return Err(format!(
            "preview batch byte budget exceeded (maximum {TEXT_PREVIEW_BATCH_MAX_TOTAL_BYTES})"
        ));
    }

    let root = state.root_for_window(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut results = Vec::with_capacity(paths.len());
        for path in paths {
            match read_text_preview(&root, &path, max_bytes) {
                Ok(preview) => results.push(TextFilePreviewDocBatch {
                    rel_path: preview.rel_path,
                    text: Some(preview.text),
                    mtime_ms: Some(preview.mtime_ms),
                    truncated: Some(preview.truncated),
                    bytes_read: Some(preview.bytes_read),
                    total_bytes: Some(preview.total_bytes),
                    error: None,
                }),
                Err(error) => results.push(TextFilePreviewDocBatch {
                    rel_path: path,
                    text: None,
                    mtime_ms: None,
                    truncated: None,
                    bytes_read: None,
                    total_bytes: None,
                    error: Some(error),
                }),
            }
        }
        results
    })
    .await
    .map_err(|e| e.to_string())
}

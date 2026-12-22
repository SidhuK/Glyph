use crate::Core;
use serde::Serialize;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

use crate::{io_atomic, paths, space_fs::helpers::deny_hidden_rel_path, utils};

const EXTERNAL_MARKDOWN_LABEL_PREFIX: &str = "external-markdown-";
const EXTERNAL_MARKDOWN_EXTENSIONS: &[&str] = &["md", "markdown", "mdown"];

#[derive(Clone)]
struct ExternalMarkdownWindowEntry {
    abs_path: String,
    rel_path: Option<String>,
}

#[derive(Default)]
pub struct ExternalMarkdownState {
    paths_by_window: Mutex<HashMap<String, ExternalMarkdownWindowEntry>>,
}

impl ExternalMarkdownState {
    fn entries(
        &self,
    ) -> Result<MutexGuard<'_, HashMap<String, ExternalMarkdownWindowEntry>>, String> {
        self.paths_by_window
            .lock()
            .map_err(|_| "failed to lock external markdown state".to_string())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExternalMarkdownWindow {
    pub label: String,
    pub title: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ExternalMarkdownDoc {
    pub path: String,
    pub text: String,
    pub etag: String,
    pub mtime_ms: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct ExternalMarkdownWriteResult {
    pub etag: String,
    pub mtime_ms: u64,
}

fn is_supported_markdown_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| {
            EXTERNAL_MARKDOWN_EXTENSIONS
                .iter()
                .any(|allowed| extension.eq_ignore_ascii_case(allowed))
        })
        .unwrap_or(false)
}

fn validate_markdown_file(path: &Path) -> Result<(), String> {
    if !path.is_absolute() {
        return Err("external markdown path must be absolute".to_string());
    }
    if !is_supported_markdown_path(path) {
        return Err("unsupported external markdown file type".to_string());
    }
    let metadata = path.metadata().map_err(|error| error.to_string())?;
    if !metadata.is_file() {
        return Err("external markdown path is not a file".to_string());
    }
    Ok(())
}

fn etag_for(bytes: &[u8]) -> String {
    utils::sha256_hex(bytes)
}

fn file_name_for_title(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or("Markdown File")
        .to_string()
}

fn external_markdown_label(path: &Path) -> String {
    let path_hash = utils::sha256_hex(path.to_string_lossy().as_bytes());
    format!("{EXTERNAL_MARKDOWN_LABEL_PREFIX}{}", &path_hash[..16])
}

pub fn is_external_markdown_window(label: &str) -> bool {
    label.starts_with(EXTERNAL_MARKDOWN_LABEL_PREFIX)
}

pub fn register_external_markdown(
    core: &Core,
    path: PathBuf,
    rel_path: Option<String>,
) -> Result<ExternalMarkdownWindow, String> {
    validate_markdown_file(&path)?;
    let label = external_markdown_label(&path);
    let title = file_name_for_title(&path);
    core.external_markdown()
        .entries()?
        .entry(label.clone())
        .or_insert(ExternalMarkdownWindowEntry {
            abs_path: path.to_string_lossy().to_string(),
            rel_path,
        });
    Ok(ExternalMarkdownWindow { label, title })
}

pub fn forget_external_markdown_window(core: &Core, window: &str) -> Result<(), String> {
    core.external_markdown().entries()?.remove(window);
    Ok(())
}

pub fn open_external_markdown_path(
    core: &Core,
    window: &str,
    path: String,
) -> Result<ExternalMarkdownWindow, String> {
    let root = core.space().root_for_window(window)?;
    let rel = PathBuf::from(&path);
    deny_hidden_rel_path(&rel)?;
    let abs = paths::join_under(&root, &rel)?;
    if !abs.exists() {
        return Err("path does not exist".to_string());
    }
    if !abs.is_file() {
        return Err("path is not a file".to_string());
    }
    register_external_markdown(core, abs, Some(path))
}

pub fn external_markdown_window_path(core: &Core, window: &str) -> Result<String, String> {
    core.external_markdown()
        .entries()?
        .get(window)
        .map(|entry| entry.abs_path.clone())
        .ok_or_else(|| "external markdown file is not registered for this window".to_string())
}

pub fn external_markdown_window_rel_path(
    core: &Core,
    window: &str,
) -> Result<Option<String>, String> {
    Ok(core
        .external_markdown()
        .entries()?
        .get(window)
        .and_then(|entry| entry.rel_path.clone()))
}

fn registered_path_for_window(
    core: &Core,
    window: &str,
    supplied_path: &str,
) -> Result<PathBuf, String> {
    let registered_path = PathBuf::from(external_markdown_window_path(core, window)?);
    if Path::new(supplied_path) != registered_path {
        return Err("external markdown path does not match this window".to_string());
    }
    Ok(registered_path)
}

pub fn external_markdown_read(
    core: &Core,
    window: &str,
    path: String,
) -> Result<ExternalMarkdownDoc, String> {
    let path = registered_path_for_window(core, window, &path)?;
    validate_markdown_file(&path)?;
    let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
    let text =
        String::from_utf8(bytes.clone()).map_err(|_| "file is not valid UTF-8".to_string())?;
    Ok(ExternalMarkdownDoc {
        path: path.to_string_lossy().to_string(),
        etag: etag_for(&bytes),
        mtime_ms: utils::file_mtime_ms(&path),
        text,
    })
}

pub fn external_markdown_write(
    core: &Core,
    window: &str,
    path: String,
    text: String,
    base_mtime_ms: Option<u64>,
) -> Result<ExternalMarkdownWriteResult, String> {
    let path = registered_path_for_window(core, window, &path)?;
    validate_markdown_file(&path)?;
    if let Some(expected) = base_mtime_ms {
        let actual = utils::file_mtime_ms(&path);
        if actual != 0 && actual != expected {
            return Err("conflict: on-disk file changed since it was opened".to_string());
        }
    }

    let bytes = text.into_bytes();
    io_atomic::write_atomic(&path, &bytes).map_err(|error| error.to_string())?;
    Ok(ExternalMarkdownWriteResult {
        etag: etag_for(&bytes),
        mtime_ms: utils::file_mtime_ms(&path),
    })
}

pub fn external_markdown_reveal(core: &Core, window: &str) -> Result<(), String> {
    let path = PathBuf::from(external_markdown_window_path(core, window)?);
    crate::space_fs::read_write::paths::reveal_file_manager_path(&path)
}

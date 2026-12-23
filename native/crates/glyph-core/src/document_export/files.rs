use std::path::{Path, PathBuf};

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use serde::Serialize;

use crate::{io_atomic, space_images::read_space_image, Core};

const SPACE_CHANGED: &str = "The active space changed during document export.";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentImageData {
    pub rel_path: String,
    pub data_url: Option<String>,
}

fn read_image_data(root: &Path, rel_path: String) -> DocumentImageData {
    let data_url = read_space_image(root, Path::new(&rel_path))
        .map(|(mime, bytes)| format!("data:{mime};base64,{}", BASE64.encode(bytes)));
    DocumentImageData { rel_path, data_url }
}

fn expected_root(core: &Core, window: &str, expected: &str) -> Result<PathBuf, String> {
    let root = core.space().root_for_window(window)?;
    if root != Path::new(expected) {
        return Err(SPACE_CHANGED.to_string());
    }
    Ok(root)
}

pub fn docx_file_name(file_name: &str) -> Result<String, String> {
    Path::new(file_name)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .ok_or_else(|| "Document export file name is invalid.".to_string())
}

pub fn document_write_docx(
    core: &Core,
    window: &str,
    expected_space_path: &str,
    destination: &Path,
    bytes: &[u8],
) -> Result<PathBuf, String> {
    expected_root(core, window, expected_space_path)?;
    let mut destination = destination.to_path_buf();
    let has_docx_extension = destination
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("docx"));
    if !has_docx_extension {
        destination.set_extension("docx");
    }
    io_atomic::write_atomic(&destination, bytes).map_err(|error| error.to_string())?;
    Ok(destination)
}

pub fn document_read_images_batch(
    core: &Core,
    window: &str,
    expected_space_path: &str,
    paths: Vec<String>,
) -> Result<Vec<DocumentImageData>, String> {
    let root = expected_root(core, window, expected_space_path)?;
    let images = paths
        .into_iter()
        .map(|path| read_image_data(&root, path))
        .collect();
    expected_root(core, window, expected_space_path)?;
    Ok(images)
}

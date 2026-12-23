use std::path::{Path, PathBuf};

use crate::{io_atomic, Core};

const SPACE_CHANGED: &str = "The active space changed during document export.";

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

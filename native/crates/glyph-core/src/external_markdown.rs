use std::path::{Path, PathBuf};

use crate::{paths, space_fs::helpers::deny_hidden_rel_path, utils, Core};

const WINDOW_LABEL_PREFIX: &str = "external-markdown-";
const EXTENSIONS: &[&str] = &["md", "markdown", "mdown"];

fn is_supported_markdown_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            EXTENSIONS
                .iter()
                .any(|allowed| extension.eq_ignore_ascii_case(allowed))
        })
}

pub fn external_markdown_window_label(path: &Path) -> Result<String, String> {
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
    let path_hash = utils::sha256_hex(path.to_string_lossy().as_bytes());
    Ok(format!("{WINDOW_LABEL_PREFIX}{}", &path_hash[..16]))
}

pub fn external_markdown_path_in_space(
    core: &Core,
    window: &str,
    path: &str,
) -> Result<PathBuf, String> {
    let root = core.space().root_for_window(window)?;
    let rel = Path::new(path);
    deny_hidden_rel_path(rel)?;
    paths::join_under(&root, rel)
}

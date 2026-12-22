use std::path::Path;

use crate::paths;
use crate::space_fs::helpers::deny_hidden_rel_path;
use crate::space_fs::read_write::pasted_image::mime_for_extension;
use crate::Core;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpaceImage {
    pub mime: &'static str,
    pub bytes: Vec<u8>,
}

pub fn space_read_image(
    core: &Core,
    window: &str,
    rel_path: &str,
    max_bytes: Option<u64>,
) -> Result<SpaceImage, String> {
    let root = core.space().root_for_window(window)?;
    read_space_image_limited(&root, Path::new(rel_path), max_bytes)
        .map(|(mime, bytes)| SpaceImage { mime, bytes })
        .ok_or_else(|| "image not found".to_string())
}

pub(crate) fn read_space_image(root: &Path, rel: &Path) -> Option<(&'static str, Vec<u8>)> {
    read_space_image_limited(root, rel, None)
}

fn read_space_image_limited(
    root: &Path,
    rel: &Path,
    max_bytes: Option<u64>,
) -> Option<(&'static str, Vec<u8>)> {
    deny_hidden_rel_path(rel).ok()?;
    let ext = rel.extension()?.to_str()?.to_ascii_lowercase();
    let mime = mime_for_extension(&ext)?;
    let abs = paths::join_under(root, rel).ok()?;
    let canonical_path = abs.canonicalize().ok()?;
    if !canonical_path.starts_with(root) {
        return None;
    }
    let metadata = std::fs::metadata(&canonical_path).ok()?;
    if !metadata.is_file() || max_bytes.is_some_and(|max| metadata.len() > max) {
        return None;
    }
    Some((mime, std::fs::read(canonical_path).ok()?))
}

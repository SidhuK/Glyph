use std::io;
use std::path::{Component, Path, PathBuf};

use flate2::read::GzDecoder;

fn path_inside_app(path: &Path) -> io::Result<PathBuf> {
    let inside: PathBuf = path.components().skip(1).collect();
    let is_contained = inside
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    if is_contained {
        Ok(inside)
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "the update has a file outside the app",
        ))
    }
}

pub(super) fn extract_app(archive: &[u8], destination: &Path) -> io::Result<()> {
    std::fs::create_dir_all(destination)?;
    let mut archive = tar::Archive::new(GzDecoder::new(archive));
    for entry in archive.entries()? {
        let mut entry = entry?;
        let path = destination.join(path_inside_app(&entry.path()?)?);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        entry.unpack(&path)?;
    }
    Ok(())
}

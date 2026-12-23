use std::{
    fs::Permissions,
    io,
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
};

use serde::{de::DeserializeOwned, Serialize};

use crate::io_atomic;

const OPEN_TO_OTHERS: u32 = 0o077;

fn keep_private(path: &Path) -> io::Result<()> {
    if std::fs::metadata(path)?.permissions().mode() & OPEN_TO_OTHERS == 0 {
        return Ok(());
    }
    std::fs::set_permissions(path, Permissions::from_mode(io_atomic::PRIVATE_MODE))
}

fn free_name_beside(path: &Path) -> PathBuf {
    let named = |suffix: String| path.with_extension(format!("damaged{suffix}.json"));
    std::iter::once(String::new())
        .chain((2..).map(|number| format!("-{number}")))
        .map(named)
        .find(|name| std::fs::symlink_metadata(name).is_err())
        .unwrap_or_else(|| named(String::new()))
}

fn file_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

fn set_aside(path: &Path, error: &serde_json::Error) -> String {
    let name = file_name(path);
    let kept = free_name_beside(path);
    tracing::error!(%error, path = %path.display(), "a private file is damaged");
    match std::fs::rename(path, &kept) {
        Ok(()) => {
            let kept = file_name(&kept);
            format!("{name} was damaged and is now {kept}. Enter what it held again.")
        }
        Err(error) => format!("{name} is damaged and could not be set aside: {error}"),
    }
}

pub fn read<T: DeserializeOwned + Default>(path: &Path) -> Result<T, String> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(T::default()),
        Err(error) => return Err(error.to_string()),
    };
    keep_private(path).map_err(|error| error.to_string())?;
    serde_json::from_slice(&bytes).map_err(|error| set_aside(path, &error))
}

pub fn write<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|error| error.to_string())?;
    io_atomic::write_private_atomic(path, &bytes).map_err(|error| error.to_string())
}

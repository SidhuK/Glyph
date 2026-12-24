use serde::Serialize;
use std::io;
use std::path::{Path, PathBuf};

use crate::paths;

const FINDER_METADATA_FILE: &str = ".DS_Store";

#[derive(Debug, Serialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum CreateNamedSpaceError {
    NameInvalid,
    NameTaken,
    AccessDenied { message: String },
    Failed { message: String },
}

impl From<String> for CreateNamedSpaceError {
    fn from(message: String) -> Self {
        Self::Failed { message }
    }
}

impl From<io::Error> for CreateNamedSpaceError {
    fn from(error: io::Error) -> Self {
        let message = error.to_string();
        match error.kind() {
            io::ErrorKind::PermissionDenied => Self::AccessDenied { message },
            _ => Self::Failed { message },
        }
    }
}

fn folder_name(name: &str) -> Result<&str, CreateNamedSpaceError> {
    let name = name.trim();
    let has_forbidden_character = name
        .chars()
        .any(|character| matches!(character, '/' | '\\') || character.is_control());
    if name.is_empty() || name.starts_with('.') || has_forbidden_character {
        return Err(CreateNamedSpaceError::NameInvalid);
    }
    Ok(name)
}

fn is_unused_folder(path: &Path) -> io::Result<bool> {
    if !path.is_dir() {
        return Ok(false);
    }
    for entry in std::fs::read_dir(path)? {
        if entry?.file_name() != FINDER_METADATA_FILE {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn prepare_named_folder(parent: &Path, name: &str) -> Result<PathBuf, CreateNamedSpaceError> {
    let folder = paths::join_under(parent, Path::new(folder_name(name)?))
        .map_err(|_| CreateNamedSpaceError::NameInvalid)?;
    std::fs::create_dir_all(parent)?;
    match std::fs::create_dir(&folder) {
        Ok(()) => Ok(folder),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            if is_unused_folder(&folder)? {
                Ok(folder)
            } else {
                Err(CreateNamedSpaceError::NameTaken)
            }
        }
        Err(error) => Err(error.into()),
    }
}

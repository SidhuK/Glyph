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

fn is_unused_folder(path: &Path) -> io::Result<bool> {
    for entry in std::fs::read_dir(path)? {
        if entry?.file_name() != FINDER_METADATA_FILE {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn prepare_named_folder(parent: &Path, name: &str) -> Result<PathBuf, CreateNamedSpaceError> {
    if name.starts_with('.') || name.contains('/') {
        return Err(CreateNamedSpaceError::NameInvalid);
    }
    let folder = paths::join_under(parent, Path::new(name))?;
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

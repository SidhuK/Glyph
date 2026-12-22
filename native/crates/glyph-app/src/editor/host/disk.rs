use std::{
    fs,
    io::{ErrorKind, Write as _},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use gpui::SharedString;

use super::{DocumentHost, HostResult, StoredText, Version, WriteOutcome};

pub struct DiskHost {
    path: PathBuf,
}

impl DiskHost {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

fn version(path: &Path) -> std::io::Result<Version> {
    let modified = fs::metadata(path)?.modified()?;
    let since = modified.duration_since(UNIX_EPOCH).unwrap_or_default();
    Ok(Version(since.as_millis() as u64))
}

fn described(path: &Path, error: std::io::Error) -> String {
    format!("{}: {error}", path.display())
}

fn write_atomically(path: &Path, text: &str) -> std::io::Result<()> {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(".tmp");
    let temporary = path.with_file_name(name);
    let mut file = fs::File::create(&temporary)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(&temporary, path)
}

fn copy_path(path: &Path) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    (1..)
        .map(|number| match number {
            1 => format!("{stem} (unsaved edits).md"),
            _ => format!("{stem} (unsaved edits {number}).md"),
        })
        .map(|name| path.with_file_name(name))
        .find(|candidate| !candidate.exists())
        .expect("some number is free")
}

impl DocumentHost for DiskHost {
    fn id(&self) -> SharedString {
        self.path.to_string_lossy().into_owned().into()
    }

    fn read(&self) -> HostResult<StoredText> {
        let failed = |error| described(&self.path, error);
        let version = version(&self.path).map_err(failed)?;
        let text = fs::read_to_string(&self.path).map_err(failed)?;
        Ok(StoredText { text, version })
    }

    fn write(&self, text: &str, expected: Option<Version>) -> HostResult<WriteOutcome> {
        let failed = |error| described(&self.path, error);
        match version(&self.path) {
            Ok(found) if expected.is_some_and(|expected| expected != found) => {
                return Ok(WriteOutcome::Conflict);
            }
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(failed(error)),
            _ => {}
        }
        write_atomically(&self.path, text).map_err(failed)?;
        version(&self.path).map(WriteOutcome::Saved).map_err(failed)
    }

    fn keep_copy(&self, text: &str) -> HostResult<String> {
        let path = copy_path(&self.path);
        write_atomically(&path, text).map_err(|error| described(&path, error))?;
        Ok(path.to_string_lossy().into_owned())
    }
}

use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use glyph_core::io_atomic::write_atomic;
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

fn replace(path: &Path, text: &str) -> std::io::Result<()> {
    let target = match path.canonicalize() {
        Ok(target) => target,
        Err(error) if error.kind() == ErrorKind::NotFound => path.to_path_buf(),
        Err(error) => return Err(error),
    };
    let permissions = match fs::metadata(&target) {
        Ok(found) if is_read_only(&found) => return Err(ErrorKind::PermissionDenied.into()),
        Ok(found) => Some(found.permissions()),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    write_atomic(&target, text.as_bytes())?;
    match permissions {
        Some(permissions) => fs::set_permissions(&target, permissions),
        None => Ok(()),
    }
}

pub fn is_read_only(file: &fs::Metadata) -> bool {
    file.permissions().readonly()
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
        replace(&self.path, text).map_err(failed)?;
        version(&self.path).map(WriteOutcome::Saved).map_err(failed)
    }

    fn keep_copy(&self, text: &str) -> HostResult<String> {
        let path = copy_path(&self.path);
        replace(&path, text).map_err(|error| described(&path, error))?;
        Ok(path.to_string_lossy().into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_keeps_links_and_permissions_and_refuses_read_only_files() {
        use std::os::unix::fs::{PermissionsExt as _, symlink};

        let folder = tempfile::tempdir().unwrap();
        let (note, link) = (folder.path().join("note.md"), folder.path().join("link.md"));
        fs::write(&note, "old").unwrap();
        fs::set_permissions(&note, fs::Permissions::from_mode(0o600)).unwrap();
        symlink(&note, &link).unwrap();
        let host = DiskHost::new(link.clone());
        let version = host.read().unwrap().version;
        assert!(matches!(
            host.write("new", Some(version)),
            Ok(WriteOutcome::Saved(_))
        ));
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read_to_string(&note).unwrap(), "new");
        let mode = fs::metadata(&note).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        fs::set_permissions(&note, fs::Permissions::from_mode(0o400)).unwrap();
        assert!(host.write("lost", None).is_err());
        assert_eq!(fs::read_to_string(&note).unwrap(), "new");
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 2);
    }
}

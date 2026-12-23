use std::{
    fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
};

use glyph_core::{io_atomic::replace_atomic, utils::mtime_ms};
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

fn version(path: &Path) -> io::Result<Option<Version>> {
    match fs::metadata(path) {
        Ok(file) => Ok(Some(Version(mtime_ms(&file)))),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn described(path: &Path, error: io::Error) -> String {
    format!("{}: {error}", path.display())
}

fn replace(path: &Path, text: &str, expected: Option<Version>) -> io::Result<WriteOutcome> {
    if fs::metadata(path).is_ok_and(|file| is_read_only(&file)) {
        return Err(ErrorKind::PermissionDenied.into());
    }
    let is_expected = || match (version(path), expected) {
        (Ok(Some(found)), Some(expected)) => found == expected,
        (Ok(_), _) => true,
        (Err(_), _) => false,
    };
    if !is_expected() {
        return version(path).map(|_| WriteOutcome::Conflict);
    }
    let written = replace_atomic(path, text.as_bytes(), is_expected)?;
    Ok(written.map_or(WriteOutcome::Conflict, |file| {
        WriteOutcome::Saved(Version(mtime_ms(&file)))
    }))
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
        let version = version(&self.path)
            .and_then(|version| version.ok_or(ErrorKind::NotFound.into()))
            .map_err(failed)?;
        let text = fs::read_to_string(&self.path).map_err(failed)?;
        Ok(StoredText { text, version })
    }

    fn write(&self, text: &str, expected: Option<Version>) -> HostResult<WriteOutcome> {
        replace(&self.path, text, expected).map_err(|error| described(&self.path, error))
    }

    fn keep_copy(&self, text: &str) -> HostResult<String> {
        let path = copy_path(&self.path);
        replace(&path, text, None).map_err(|error| described(&path, error))?;
        Ok(path.to_string_lossy().into_owned())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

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

    const TRIES: usize = 50;

    fn save_while_it_changes(folder: &Path) -> Option<HostResult<WriteOutcome>> {
        let note = folder.join("note.md");
        fs::write(&note, "old").unwrap();
        let host = DiskHost::new(note.clone());
        let version = host.read().unwrap().version;
        let newer = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
        let text = "mine ".repeat(1_200_000);
        let is_over = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let change = scope.spawn(|| {
                while fs::read_dir(folder).unwrap().count() == 1 {
                    if is_over.load(Ordering::SeqCst) {
                        return false;
                    }
                }
                fs::write(&note, "theirs").unwrap();
                let file = fs::File::options().write(true).open(&note).unwrap();
                file.set_modified(newer).unwrap();
                true
            });
            let outcome = host.write(&text, Some(version));
            is_over.store(true, Ordering::SeqCst);
            change.join().unwrap().then_some(outcome)
        })
    }

    #[test]
    fn a_file_that_changes_during_a_save_is_a_conflict() {
        let folder = tempfile::tempdir().unwrap();
        let is_conflict = (0..TRIES).any(|_| {
            let outcome = save_while_it_changes(folder.path());
            matches!(outcome, Some(Ok(WriteOutcome::Conflict)))
        });
        assert!(is_conflict);
        let note = folder.path().join("note.md");
        assert_eq!(fs::read_to_string(note).unwrap(), "theirs");
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
    }
}

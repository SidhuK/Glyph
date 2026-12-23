use std::{
    fs::{File, Metadata, OpenOptions, Permissions},
    io::{self, Write},
    os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

pub(crate) const PRIVATE_MODE: u32 = 0o600;
const SHARED_MODE: u32 = 0o666;
const LONGEST_NAME_IN_TMP: usize = 100;

static NEXT_TMP: AtomicU64 = AtomicU64::new(0);

fn is_unsupported_sync_error(error: &io::Error) -> bool {
    match error.raw_os_error() {
        Some(45) | Some(102) => true,
        Some(95) => true,
        _ => matches!(error.kind(), io::ErrorKind::Unsupported),
    }
}

fn is_recoverable_hard_link_error(error: &io::Error) -> bool {
    match error.raw_os_error() {
        Some(18) | Some(17) => true,
        Some(45) | Some(102) | Some(95) => true,
        Some(1) | Some(50) => true,
        _ => matches!(
            error.kind(),
            io::ErrorKind::Unsupported | io::ErrorKind::CrossesDevices
        ),
    }
}

fn sync_all_best_effort(file: &File) -> io::Result<()> {
    match file.sync_all() {
        Ok(()) => Ok(()),
        Err(error) if is_unsupported_sync_error(&error) => Ok(()),
        Err(error) => Err(error),
    }
}

fn fsync_dir(path: &Path) -> io::Result<()> {
    let dir = File::open(path)?;
    sync_all_best_effort(&dir)
}

fn unique_tmp_path(dest: &Path) -> io::Result<PathBuf> {
    let parent = dest
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no parent"))?;

    let file_name = dest
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no filename"))?;

    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();

    let name = file_name.to_string_lossy();
    let name = &name[..name.floor_char_boundary(LONGEST_NAME_IN_TMP)];
    let pid = std::process::id();
    let number = NEXT_TMP.fetch_add(1, Ordering::Relaxed);
    Ok(parent.join(format!(".{name}.tmp.{pid}.{now_ms}.{number}")))
}

fn discard_tmp(tmp: &Path) {
    if let Err(error) = std::fs::remove_file(tmp) {
        tracing::warn!(%error, "could not remove a temporary file");
    }
}

fn write_tmp(tmp: &Path, bytes: &[u8], permissions: Option<Permissions>) -> io::Result<()> {
    let mode = permissions.as_ref().map_or(SHARED_MODE, |_| PRIVATE_MODE);
    let mut options = OpenOptions::new();
    let mut file = options.write(true).create_new(true).mode(mode).open(tmp)?;
    if let Some(Err(error)) = permissions.map(|permissions| file.set_permissions(permissions)) {
        tracing::warn!(%error, "a file could not keep its permissions");
    }
    file.write_all(bytes)
        .and_then(|()| sync_all_best_effort(&file))
        .inspect_err(|_| discard_tmp(tmp))
}

fn link_target(dest: &Path) -> io::Result<PathBuf> {
    match std::fs::symlink_metadata(dest) {
        Ok(found) if found.is_symlink() => match dest.canonicalize() {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(dest.to_path_buf()),
            target => target,
        },
        _ => Ok(dest.to_path_buf()),
    }
}

fn permissions_of(path: &Path) -> Option<Permissions> {
    std::fs::metadata(path)
        .ok()
        .map(|found| found.permissions())
}

pub fn write_atomic(dest: &Path, bytes: &[u8]) -> io::Result<()> {
    replace_atomic(dest, bytes, || true).map(|_| ())
}

pub fn write_private_atomic(dest: &Path, bytes: &[u8]) -> io::Result<()> {
    let private = |_: &Path| Some(Permissions::from_mode(PRIVATE_MODE));
    replace_with(dest, bytes, private, || true).map(|_| ())
}

pub fn replace_atomic(
    dest: &Path,
    bytes: &[u8],
    may_replace: impl FnOnce() -> bool,
) -> io::Result<Option<Metadata>> {
    replace_with(dest, bytes, permissions_of, may_replace)
}

fn replace_with(
    dest: &Path,
    bytes: &[u8],
    permissions: impl FnOnce(&Path) -> Option<Permissions>,
    may_replace: impl FnOnce() -> bool,
) -> io::Result<Option<Metadata>> {
    let dest = &link_target(dest)?;
    let parent = dest
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no parent"))?;
    std::fs::create_dir_all(parent)?;

    let tmp = unique_tmp_path(dest)?;

    write_tmp(&tmp, bytes, permissions(dest))?;
    #[cfg(test)]
    interruption::happen();

    if !may_replace() {
        discard_tmp(&tmp);
        return Ok(None);
    }
    std::fs::rename(&tmp, dest).inspect_err(|_| discard_tmp(&tmp))?;
    let written = std::fs::metadata(dest)?;
    fsync_dir(parent)?;

    Ok(Some(written))
}

pub fn write_atomic_create_new(dest: &Path, bytes: &[u8]) -> io::Result<bool> {
    let parent = dest
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no parent"))?;
    std::fs::create_dir_all(parent)?;

    let tmp = unique_tmp_path(dest)?;

    write_tmp(&tmp, bytes, None)?;

    match std::fs::hard_link(&tmp, dest) {
        Ok(()) => {
            std::fs::remove_file(&tmp)?;
            fsync_dir(parent)?;
            Ok(true)
        }
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            let _ = std::fs::remove_file(&tmp);
            Ok(false)
        }
        Err(error) if is_recoverable_hard_link_error(&error) => {
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(dest)
            {
                Ok(mut f) => {
                    if let Err(write_error) =
                        f.write_all(bytes).and_then(|()| sync_all_best_effort(&f))
                    {
                        drop(f);
                        let _ = std::fs::remove_file(&tmp);
                        let _ = std::fs::remove_file(dest);
                        return Err(write_error);
                    }
                }
                Err(create_error) if create_error.kind() == io::ErrorKind::AlreadyExists => {
                    let _ = std::fs::remove_file(&tmp);
                    return Ok(false);
                }
                Err(create_error) => {
                    let _ = std::fs::remove_file(&tmp);
                    return Err(create_error);
                }
            }
            std::fs::remove_file(&tmp)?;
            fsync_dir(parent)?;
            Ok(true)
        }
        Err(error) => {
            let _ = std::fs::remove_file(&tmp);
            Err(error)
        }
    }
}

pub fn copy_atomic(src: &Path, dest: &Path) -> io::Result<()> {
    let parent = dest
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no parent"))?;
    std::fs::create_dir_all(parent)?;

    let tmp = unique_tmp_path(dest)?;

    let mut source = File::open(src)?;
    copy_to_tmp(&mut source, &tmp)
        .and_then(|()| std::fs::rename(&tmp, dest))
        .inspect_err(|_| discard_tmp(&tmp))?;
    fsync_dir(parent)?;

    Ok(())
}

fn copy_to_tmp(source: &mut File, tmp: &Path) -> io::Result<()> {
    let mut target = File::create(tmp)?;
    io::copy(source, &mut target)?;
    sync_all_best_effort(&target)
}

#[cfg(test)]
pub mod interruption {
    use std::cell::RefCell;

    type Interruption = Box<dyn FnOnce()>;

    thread_local! {
        static NEXT: RefCell<Option<Interruption>> = const { RefCell::new(None) };
    }

    pub fn before_next_replace(act: impl FnOnce() + 'static) {
        NEXT.set(Some(Box::new(act)));
    }

    pub(super) fn happen() {
        if let Some(act) = NEXT.take() {
            act();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_write_leaves_no_temporary_file() {
        let folder = std::env::temp_dir().join(format!("glyph-atomic-{}", uuid::Uuid::new_v4()));
        let dest = folder.join("note.md");
        std::fs::create_dir_all(&dest).unwrap();

        assert!(write_atomic(&dest, b"text").is_err());
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);

        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_failed_copy_leaves_no_temporary_file() {
        let folder = folder();
        let source = folder.join("source");
        std::fs::create_dir(&source).unwrap();

        assert!(copy_atomic(&source, &folder.join("copy")).is_err());
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);

        std::fs::remove_dir_all(&folder).unwrap();
    }

    fn folder() -> PathBuf {
        let folder = std::env::temp_dir().join(format!("glyph-atomic-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_linked_or_private_file_stays_so() {
        use std::os::unix::fs::{symlink, PermissionsExt};

        let folder = folder();
        let (note, link) = (folder.join("note.md"), folder.join("link.md"));
        std::fs::write(&note, "old").unwrap();
        std::fs::set_permissions(&note, std::fs::Permissions::from_mode(0o600)).unwrap();
        symlink("note.md", &link).unwrap();

        write_atomic(&link, b"new").unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(std::fs::read_to_string(&note).unwrap(), "new");
        let mode = std::fs::metadata(&note).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);

        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_file_with_the_longest_name_can_be_written() {
        let folder = folder();
        let dest = folder.join(format!("{}.md", "日".repeat(84)));
        write_atomic(&dest, b"text").unwrap();
        assert_eq!(std::fs::read_to_string(&dest).unwrap(), "text");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn writes_at_the_same_moment_do_not_share_a_temporary_file() {
        let folder = folder();
        let dest = folder.join("note.md");
        std::thread::scope(|scope| {
            for letter in *b"abcd" {
                let dest = &dest;
                scope.spawn(move || {
                    for _ in 0..200 {
                        write_atomic(dest, &[letter; 9_000]).unwrap();
                        let text = std::fs::read(dest).unwrap();
                        assert_eq!(text.len(), 9_000);
                        assert!(text.iter().all(|found| *found == text[0]));
                    }
                });
            }
        });
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

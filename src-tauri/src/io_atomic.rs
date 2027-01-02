use std::{
    fs::File,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_TMP_ID: AtomicU64 = AtomicU64::new(0);

fn is_unsupported_sync_error(error: &io::Error) -> bool {
    match error.raw_os_error() {
        // macOS ENOTSUP/EOPNOTSUPP
        Some(45) | Some(102) => true,
        // Linux ENOTSUP/EOPNOTSUPP
        Some(95) => true,
        _ => matches!(error.kind(), io::ErrorKind::Unsupported),
    }
}

fn is_recoverable_hard_link_error(error: &io::Error) -> bool {
    match error.raw_os_error() {
        // Unix EXDEV, Windows ERROR_NOT_SAME_DEVICE.
        Some(18) | Some(17) => true,
        // macOS ENOTSUP/EOPNOTSUPP, Linux ENOTSUP/EOPNOTSUPP.
        Some(45) | Some(102) | Some(95) => true,
        // Windows ERROR_INVALID_FUNCTION/ERROR_NOT_SUPPORTED.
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

    dest.file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no filename"))?;

    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();

    let pid = std::process::id();
    let tmp_id = NEXT_TMP_ID.fetch_add(1, Ordering::Relaxed);
    Ok(parent.join(format!(".glyph.tmp.{pid}.{now_ms}.{tmp_id}")))
}

pub fn write_atomic(dest: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = dest
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no parent"))?;
    std::fs::create_dir_all(parent)?;

    let tmp = unique_tmp_path(dest)?;

    {
        let mut f = File::create(&tmp)?;
        f.write_all(bytes)?;
        sync_all_best_effort(&f)?;
    }

    std::fs::rename(&tmp, dest)?;
    fsync_dir(parent)?;

    Ok(())
}

pub fn write_atomic_create_new(dest: &Path, bytes: &[u8]) -> io::Result<bool> {
    let parent = dest
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no parent"))?;
    std::fs::create_dir_all(parent)?;

    let tmp = unique_tmp_path(dest)?;

    {
        let mut f = File::create(&tmp)?;
        f.write_all(bytes)?;
        sync_all_best_effort(&f)?;
    }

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

    {
        let mut source = File::open(src)?;
        let mut target = File::create(&tmp)?;
        io::copy(&mut source, &mut target)?;
        sync_all_best_effort(&target)?;
    }

    std::fs::rename(&tmp, dest)?;
    fsync_dir(parent)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{unique_tmp_path, write_atomic};

    #[test]
    fn back_to_back_temp_paths_differ() {
        let dest = Path::new("/space/ai.json");
        let paths: std::collections::HashSet<_> = (0..1000)
            .map(|_| unique_tmp_path(dest).expect("temp path"))
            .collect();
        assert_eq!(paths.len(), 1000);
    }

    #[test]
    fn writes_a_file_whose_name_fills_the_length_limit() {
        let root = std::env::temp_dir().join(format!("glyph-io-atomic-{}", uuid::Uuid::new_v4()));
        let dest = root.join(format!("{}.md", "n".repeat(252)));

        write_atomic(&dest, b"note").expect("write file with a long name");

        assert_eq!(std::fs::read(&dest).expect("read file"), b"note");
    }
}

use std::{
    fs::File,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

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

    let pid = std::process::id();
    let tmp_name = format!(".{}.tmp.{}.{}", file_name.to_string_lossy(), pid, now_ms);
    Ok(parent.join(tmp_name))
}

fn discard_tmp(tmp: &Path) {
    if let Err(error) = std::fs::remove_file(tmp) {
        tracing::warn!(%error, "could not remove a temporary file");
    }
}

fn write_tmp(tmp: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create(tmp)?;
    file.write_all(bytes)
        .and_then(|()| sync_all_best_effort(&file))
        .inspect_err(|_| discard_tmp(tmp))
}

pub fn write_atomic(dest: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = dest
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no parent"))?;
    std::fs::create_dir_all(parent)?;

    let tmp = unique_tmp_path(dest)?;

    write_tmp(&tmp, bytes)?;

    std::fs::rename(&tmp, dest).inspect_err(|_| discard_tmp(&tmp))?;
    fsync_dir(parent)?;

    Ok(())
}

pub fn write_atomic_create_new(dest: &Path, bytes: &[u8]) -> io::Result<bool> {
    let parent = dest
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no parent"))?;
    std::fs::create_dir_all(parent)?;

    let tmp = unique_tmp_path(dest)?;

    write_tmp(&tmp, bytes)?;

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

    std::fs::rename(&tmp, dest).inspect_err(|_| discard_tmp(&tmp))?;
    fsync_dir(parent)?;

    Ok(())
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
}

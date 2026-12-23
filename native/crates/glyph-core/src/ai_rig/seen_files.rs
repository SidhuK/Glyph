use std::{
    collections::HashMap,
    ops::Range,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

struct Seen {
    mtime_ms: u64,
    seen_to: usize,
    len: usize,
}

#[derive(Clone, Default)]
pub struct SeenFiles(Arc<Mutex<HashMap<PathBuf, Seen>>>);

fn key(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

impl SeenFiles {
    fn files(&self) -> MutexGuard<'_, HashMap<PathBuf, Seen>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn read(&self, path: &Path, mtime_ms: u64, part: Range<usize>, len: usize) {
        let mut files = self.files();
        let seen = files.entry(key(path)).or_insert(Seen {
            mtime_ms,
            seen_to: 0,
            len,
        });
        if seen.mtime_ms != mtime_ms || seen.len != len {
            *seen = Seen {
                mtime_ms,
                seen_to: 0,
                len,
            };
        }
        if part.start <= seen.seen_to {
            seen.seen_to = seen.seen_to.max(part.end);
        }
    }

    pub fn written(&self, path: &Path, mtime_ms: u64, len: usize) {
        let seen = Seen {
            mtime_ms,
            seen_to: len,
            len,
        };
        self.files().insert(key(path), seen);
    }

    pub fn patched(&self, path: &Path, before_ms: u64, after_ms: u64, len: usize) {
        if self.version_to_replace(path) == Ok(before_ms) {
            self.written(path, after_ms, len);
        }
    }

    pub fn version_to_replace(&self, path: &Path) -> Result<u64, &'static str> {
        match self.files().get(&key(path)) {
            None => Err("this file exists and was not read; use read_file before overwriting it"),
            Some(seen) if seen.seen_to < seen.len => Err(
                "only a part of this file was read; read the rest with read_file and offset, or use apply_patch",
            ),
            Some(seen) => Ok(seen.mtime_ms),
        }
    }
}

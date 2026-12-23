use crate::Core;
use notify::event::{EventKind, ModifyKind};
use notify::Watcher;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc as std_mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::diagnostics::contained;
use crate::index::health::{self, Keeper};
use crate::note_mutation::{emit_changed, indexed_ids_at_or_under, SpaceChange};
use crate::{index, paths, utils};

use super::state::{has_recent_local_change, RecentLocalChanges};

const DEBOUNCE: Duration = Duration::from_millis(100);
const INDEX_OPEN_RETRY: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Default)]
struct Seen {
    structural: bool,
    outside: bool,
}

enum Signal {
    Path { rel: String, seen: Seen },
    CheckIndex,
    Rescan,
}

struct IndexKeeper(std_mpsc::Sender<Signal>);

impl Keeper for IndexKeeper {
    fn check(&self) {
        let _ = self.0.send(Signal::CheckIndex);
    }

    fn refill(&self) {
        let _ = self.0.send(Signal::Rescan);
    }
}

#[derive(Default)]
struct Batch {
    paths: HashMap<String, Seen>,
    checks_index: bool,
    rescan: bool,
}

impl Batch {
    fn add(&mut self, signal: Signal) {
        match signal {
            Signal::Path { rel, seen } => {
                let known = self.paths.entry(rel).or_default();
                known.structural |= seen.structural;
                known.outside |= seen.outside;
            }
            Signal::CheckIndex => self.checks_index = true,
            Signal::Rescan => self.rescan = true,
        }
    }

    fn is_empty(&self) -> bool {
        self.paths.is_empty() && !self.rescan && !self.checks_index
    }
}

fn rel_under_root(root: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(root).ok()?;
    let rel_s = rel
        .components()
        .filter_map(|c| c.as_os_str().to_str())
        .collect::<Vec<_>>()
        .join("/");
    if rel_s.is_empty() || rel_s.split('/').any(|part| part.starts_with('.')) {
        return None;
    }
    Some(rel_s)
}

fn index_markdown(conn: &rusqlite::Connection, rel: &str, abs: &Path) -> Result<(), String> {
    let markdown = std::fs::read_to_string(abs).map_err(|error| error.to_string())?;
    index::index_note_with_conn(conn, rel, &markdown, abs)
}

fn is_own_change(conn: &rusqlite::Connection, rel: &str, abs: &Path) -> bool {
    !utils::is_markdown_path(abs) || index::is_indexed_as_on_disk(conn, rel, abs)
}

fn holds_markdown(dir: &Path) -> bool {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return true;
        };
        for entry in entries {
            let Ok(entry) = entry else {
                return true;
            };
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let path = entry.path();
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => stack.push(path),
                Ok(kind) if kind.is_file() && utils::is_markdown_path(&path) => return true,
                Ok(_) => {}
                Err(_) => return true,
            }
        }
    }
    false
}

fn unindex_vanished(conn: &rusqlite::Connection, rel: &str) -> Result<(), String> {
    let mut first_error = None;
    for note_id in indexed_ids_at_or_under(conn, rel)? {
        if let Err(error) = index::remove_note_with_conn(conn, &note_id) {
            tracing::warn!(%note_id, %error, "could not unindex removed note");
            first_error.get_or_insert(error);
        }
    }
    first_error.map_or(Ok(()), Err)
}

fn apply_batch(
    conn: rusqlite::Connection,
    root: &Path,
    space_path: &str,
    batch: Batch,
) -> Vec<SpaceChange> {
    let mut changes = Vec::new();
    let mut needs_sync = batch.rescan;
    for (rel, seen) in batch.paths {
        let Ok(abs) = paths::join_under(root, Path::new(&rel)) else {
            continue;
        };
        if !seen.outside && is_own_change(&conn, &rel, &abs) {
            continue;
        }
        match std::fs::metadata(&abs) {
            Ok(meta) if meta.is_dir() => {
                if seen.structural {
                    needs_sync |= holds_markdown(&abs);
                    changes.push(SpaceChange::create(space_path, rel));
                }
            }
            Ok(_) => {
                if utils::is_markdown_path(&abs) {
                    if let Err(error) = index_markdown(&conn, &rel, &abs) {
                        tracing::warn!(note_id = %rel, %error, "could not index external change");
                    }
                    changes.push(SpaceChange::content(space_path, rel));
                } else if seen.structural {
                    changes.push(SpaceChange::create(space_path, rel));
                } else {
                    changes.push(SpaceChange::content(space_path, rel));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if let Err(error) = unindex_vanished(&conn, &rel) {
                    tracing::warn!(path = %rel, %error, "could not unindex external removal");
                }
                changes.push(SpaceChange::remove(space_path, rel, true));
            }
            Err(error) => tracing::warn!(path = %rel, %error, "could not stat external change"),
        }
    }
    drop(conn);
    if needs_sync {
        if let Err(error) = index::sync(root, |_, _| {}) {
            tracing::warn!(%error, "could not reconcile note index after external change");
        }
    }
    if batch.rescan {
        changes.push(SpaceChange::create(space_path, ""));
    }
    changes
}

fn run_index_thread(
    rx: std_mpsc::Receiver<Signal>,
    core: Core,
    root: PathBuf,
    window_label: String,
    note_mutation_mutex: Arc<Mutex<()>>,
) {
    let space_path = root.to_string_lossy().to_string();
    let mut batch = Batch::default();
    loop {
        if batch.is_empty() {
            let Ok(signal) = rx.recv() else {
                return;
            };
            batch.add(signal);
        }

        let deadline = Instant::now() + DEBOUNCE;
        while let Some(remaining) = deadline.checked_duration_since(Instant::now()) {
            match rx.recv_timeout(remaining) {
                Ok(signal) => batch.add(signal),
                Err(std_mpsc::RecvTimeoutError::Timeout) => break,
                Err(std_mpsc::RecvTimeoutError::Disconnected) => return,
            }
        }

        let guard = note_mutation_mutex
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let conn = match index::open_db(&root) {
            Ok(conn) => conn,
            Err(error) => {
                drop(guard);
                tracing::warn!(%error, "could not open note index for watcher batch");
                std::thread::sleep(INDEX_OPEN_RETRY);
                continue;
            }
        };
        let batch = std::mem::take(&mut batch);
        let changes =
            contained(|| apply_batch(conn, &root, &space_path, batch)).unwrap_or_else(|_| {
                tracing::error!("changes to files were not indexed because of a panic");
                vec![SpaceChange::create(&space_path, "")]
            });
        drop(guard);
        if !changes.is_empty() {
            emit_changed(
                &core,
                &window_label,
                &SpaceChange::batch(&space_path, changes),
            );
        }
    }
}

pub fn create_notes_watcher(
    core: Core,
    root: PathBuf,
    window_label: String,
    recent_local_changes: RecentLocalChanges,
    note_mutation_mutex: Arc<Mutex<()>>,
) -> Result<notify::RecommendedWatcher, String> {
    let (tx, rx) = std_mpsc::channel::<Signal>();
    let index_root = root.clone();
    std::thread::spawn(move || {
        run_index_thread(rx, core, index_root, window_label, note_mutation_mutex)
    });

    let keeper: Arc<IndexKeeper> = Arc::new(IndexKeeper(tx));
    let waiting = Arc::downgrade(&keeper);
    let database = index::db::db_path(&root)?;
    health::keep(database.clone(), waiting);
    let index_dir = database.parent().map(Path::to_path_buf);
    let watched_index_dir = index_dir.clone();

    let watch_root = root.clone();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let event = match res {
            Ok(event) => event,
            Err(error) => {
                tracing::warn!(%error, "space watcher error");
                return;
            }
        };
        if event.need_rescan() {
            keeper.refill();
            return;
        }
        let is_of_index =
            |path: &PathBuf| index_dir.as_ref().is_some_and(|dir| path.starts_with(dir));
        if event.paths.iter().any(is_of_index) {
            if !database.exists() {
                keeper.check();
            }
            return;
        }
        let structural = match event.kind {
            EventKind::Create(_)
            | EventKind::Remove(_)
            | EventKind::Modify(ModifyKind::Name(_)) => true,
            EventKind::Modify(_) => false,
            _ => return,
        };
        for path in &event.paths {
            let Some(rel) = rel_under_root(&watch_root, path) else {
                continue;
            };
            let outside = !has_recent_local_change(&recent_local_changes, &rel);
            let seen = Seen {
                structural,
                outside,
            };
            let _ = keeper.0.send(Signal::Path { rel, seen });
        }
    })
    .map_err(|e| e.to_string())?;

    watcher
        .watch(&root, notify::RecursiveMode::Recursive)
        .map_err(|e: notify::Error| e.to_string())?;
    if let Some(dir) = watched_index_dir {
        watcher
            .watch(&dir, notify::RecursiveMode::NonRecursive)
            .map_err(|e| e.to_string())?;
    }

    Ok(watcher)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::space_write_text;
    use crate::test_support::TestCore;

    #[test]
    fn an_index_deleted_while_the_space_is_open_is_filled_again() {
        let core = TestCore::new();
        let root = core.open_space("main");
        for note in ["a.md", "b.md"] {
            space_write_text(&core, "main", note.into(), "text".into(), None).unwrap();
        }
        std::thread::sleep(DEBOUNCE * 4);
        std::fs::remove_file(index::db::db_path(&root).unwrap()).unwrap();
        space_write_text(&core, "main", "c.md".into(), "text".into(), None).unwrap();
        let indexed = || {
            let conn = index::open_db(&root).unwrap();
            let count = "SELECT COUNT(*) FROM notes WHERE id IN ('a.md', 'b.md', 'c.md')";
            conn.query_row(count, [], |row| row.get::<_, i64>(0))
                .unwrap()
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        while indexed() != 3 {
            assert!(Instant::now() < deadline, "the index is stale");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn a_damaged_or_deleted_index_is_filled_again_without_another_change() {
        const INDEXED: &str = "SELECT COUNT(preview) FROM notes WHERE id IN ('a.md', 'b.md')";
        let core = TestCore::new();
        let root = core.open_space("main");
        for note in ["a.md", "b.md"] {
            space_write_text(&core, "main", note.into(), "text".into(), None).unwrap();
        }
        std::thread::sleep(DEBOUNCE * 4);
        let database = index::db::db_path(&root).unwrap();
        let count = || -> rusqlite::Result<i64> {
            let conn = index::open_db(&root).unwrap();
            conn.query_row(INDEXED, [], |row| row.get(0))
        };
        let comes_back = |step: &str| {
            let deadline = Instant::now() + Duration::from_secs(5);
            while count() != Ok(2) {
                assert!(Instant::now() < deadline, "{step}: the index stays broken");
                std::thread::sleep(Duration::from_millis(20));
            }
        };
        comes_back("at first");
        std::fs::remove_file(&database).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while !database.exists() {
            assert!(Instant::now() < deadline, "nobody noticed the deletion");
            std::thread::sleep(Duration::from_millis(20));
        }
        comes_back("deleted");
        let checkpoint = "PRAGMA wal_checkpoint(TRUNCATE)";
        let conn = index::open_db(&root).unwrap();
        conn.query_row(checkpoint, [], |_| Ok(())).unwrap();
        drop(conn);
        let mut bytes = std::fs::read(&database).unwrap();
        bytes[4096..].fill(0x5a);
        std::fs::write(&database, bytes).unwrap();
        comes_back("damaged");
    }

    #[test]
    fn an_outside_change_right_after_a_save_is_indexed() {
        let core = TestCore::new();
        let root = core.open_space("main");
        let write = |text: &str| {
            space_write_text(&core, "main", "a.md".into(), text.into(), None).unwrap();
        };
        write("mine");
        std::thread::sleep(DEBOUNCE);
        std::fs::write(root.join("a.md"), "theirs #outside").unwrap();
        let has_tag = || {
            let conn = index::open_db(&root).unwrap();
            conn.query_row(
                "SELECT COUNT(*) FROM tags WHERE tag = 'outside'",
                [],
                |row| row.get::<_, i64>(0),
            )
            .unwrap()
                == 1
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        while !has_tag() {
            assert!(Instant::now() < deadline, "the index is stale");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

use std::os::raw::c_int;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, Once, Weak};

use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
use rusqlite::{ffi, trace, Connection};

static DAMAGE_REPORTS: AtomicU64 = AtomicU64::new(0);
static KEEPERS: Mutex<Vec<(PathBuf, Weak<dyn Keeper>)>> = Mutex::new(Vec::new());

pub(crate) trait Keeper: Send + Sync {
    fn check(&self);
    fn refill(&self);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Depth {
    Header,
    EveryPage,
}

fn keepers() -> MutexGuard<'static, Vec<(PathBuf, Weak<dyn Keeper>)>> {
    let mut keepers = KEEPERS.lock().unwrap_or_else(|p| p.into_inner());
    keepers.retain(|(_, keeper)| keeper.strong_count() > 0);
    keepers
}

pub(crate) fn keep(db_path: PathBuf, keeper: Weak<dyn Keeper>) {
    keepers().push((db_path, keeper));
}

fn on_sqlite_message(code: c_int, message: &str) {
    let primary = code & 0xff;
    if !matches!(primary, ffi::SQLITE_CORRUPT | ffi::SQLITE_NOTADB) {
        return;
    }
    tracing::warn!(code, message, "SQLite met damaged data");
    DAMAGE_REPORTS.fetch_add(1, Ordering::SeqCst);
    for (_, keeper) in keepers().iter() {
        if let Some(keeper) = keeper.upgrade() {
            keeper.check();
        }
    }
}

pub(super) fn listen() {
    static LISTENING: Once = Once::new();
    LISTENING.call_once(|| {
        if let Err(error) = unsafe { trace::config_log(Some(on_sqlite_message)) } {
            tracing::warn!(%error, "damage in the note index is only seen at the next start");
        }
    });
}

pub(super) fn damage_reports() -> u64 {
    DAMAGE_REPORTS.load(Ordering::SeqCst)
}

pub(super) fn ask_for_refill(db_path: &Path) {
    for (path, keeper) in keepers().iter() {
        if let Some(keeper) = keeper.upgrade().filter(|_| path == db_path) {
            keeper.refill();
        }
    }
}

pub(super) fn is_damaged(path: &Path, depth: Depth) -> bool {
    let checked = Connection::open(path).and_then(|conn| match depth {
        Depth::Header => conn
            .query_row("PRAGMA schema_version", [], |row| row.get::<_, i64>(0))
            .map(|_| false),
        Depth::EveryPage => conn
            .query_row("PRAGMA quick_check(1)", [], |row| row.get::<_, String>(0))
            .map(|found| found != "ok"),
    });
    checked.unwrap_or_else(|error| {
        let code = error.sqlite_error_code();
        matches!(code, Some(DatabaseCorrupt | NotADatabase))
    })
}

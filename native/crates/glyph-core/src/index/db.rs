use crate::glyph_paths;
use crate::index::paths;
use std::collections::HashMap;
use std::ffi::CString;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use super::health::{ask_for_refill, damage_reports, is_damaged, listen, Depth};
use super::schema::ensure_schema;

const INDEX_DB_VERSION: i32 = 13;
const WAL_SIZE_LIMIT_BYTES: i64 = 1_048_576;
const MOST_REPAIRS: u8 = 3;

#[derive(Clone, Copy)]
struct Known {
    damage_reports: u64,
    repairs: u8,
}

fn schema_cache() -> &'static Mutex<HashMap<PathBuf, Known>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, Known>>> = OnceLock::new();
    CACHE.get_or_init(Mutex::default)
}

fn migrate_if_needed(conn: &rusqlite::Connection) -> Result<(), String> {
    let current_version: i32 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|e| e.to_string())?;

    if current_version >= INDEX_DB_VERSION {
        return Ok(());
    }

    if current_version < 2 {
        migrate_tags_table(conn)?;
    }

    if current_version < 3 {
        migrate_frontmatter_property_kinds(conn)?;
    }

    if current_version < 5 {
        migrate_status_property_kinds(conn)?;
    }

    if current_version < 6 {
        migrate_priority_property_kinds(conn)?;
    }

    if current_version < 7 {
        migrate_checklist_summary_columns(conn)?;
    }

    if current_version < 12 {
        migrate_checklist_items(conn)?;
    }

    if current_version < 13 {
        migrate_titles_to_file_names(conn)?;
    }

    conn.pragma_update(None, "user_version", INDEX_DB_VERSION)
        .map_err(|e| e.to_string())?;

    Ok(())
}

fn table_has_column(
    conn: &rusqlite::Connection,
    table_name: &str,
    column_name: &str,
) -> Result<bool, String> {
    let pragma = format!("PRAGMA table_info({table_name})");
    let mut stmt = conn.prepare(&pragma).map_err(|e| e.to_string())?;
    let mut rows = stmt.query([]).map_err(|e| e.to_string())?;
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let name = row.get::<_, String>(1).map_err(|e| e.to_string())?;
        if name == column_name {
            return Ok(true);
        }
    }
    Ok(false)
}

fn migrate_tags_table(conn: &rusqlite::Connection) -> Result<(), String> {
    if !table_has_column(conn, "tags", "is_explicit")? {
        conn.execute(
            "ALTER TABLE tags ADD COLUMN is_explicit INTEGER NOT NULL DEFAULT 0 CHECK (is_explicit IN (0,1))",
            [],
        )
        .map_err(|e| e.to_string())?;
    }
    conn.execute(
        "CREATE INDEX IF NOT EXISTS tags_tag_explicit_idx ON tags(tag, is_explicit)",
        [],
    )
    .map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM tags", [])
        .map_err(|e| e.to_string())?;
    tracing::info!("Cleared legacy tag rows; next rebuild will repopulate hierarchical tags");
    Ok(())
}

fn migrate_frontmatter_property_kinds(conn: &rusqlite::Connection) -> Result<(), String> {
    conn.execute(
        "UPDATE note_properties
         SET value_type = 'text'
         WHERE value_type NOT IN ('text', 'url', 'date', 'checkbox', 'tags', 'status', 'priority')",
        [],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn migrate_status_property_kinds(conn: &rusqlite::Connection) -> Result<(), String> {
    conn.execute(
        "UPDATE note_properties
         SET value_type = 'status'
         WHERE value_type = 'text'
           AND (
             lower(replace(replace(trim(key), '_', ' '), '-', ' ')) IN
               ('status')
             OR lower(replace(replace(trim(key), '_', ' '), '-', ' ')) LIKE '% status'
           )",
        [],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn migrate_checklist_summary_columns(conn: &rusqlite::Connection) -> Result<(), String> {
    if !table_has_column(conn, "notes", "checklist_total")? {
        conn.execute(
            "ALTER TABLE notes ADD COLUMN checklist_total INTEGER NOT NULL DEFAULT 0",
            [],
        )
        .map_err(|e| e.to_string())?;
    }
    if !table_has_column(conn, "notes", "checklist_completed")? {
        conn.execute(
            "ALTER TABLE notes ADD COLUMN checklist_completed INTEGER NOT NULL DEFAULT 0",
            [],
        )
        .map_err(|e| e.to_string())?;
    }

    conn.execute_batch("DROP TABLE IF EXISTS tasks; DROP TABLE IF EXISTS tasks_fts;")
        .map_err(|e| e.to_string())
}

fn migrate_checklist_items(conn: &rusqlite::Connection) -> Result<(), String> {
    conn.execute("DROP TABLE IF EXISTS checklist_items", [])
        .map_err(|e| e.to_string())?;
    ensure_schema(conn)?;
    conn.execute(
        "CREATE INDEX IF NOT EXISTS checklist_items_due
         ON checklist_items(due) WHERE status_kind IN ('todo', 'in_progress')",
        [],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn migrate_titles_to_file_names(conn: &rusqlite::Connection) -> Result<(), String> {
    let note_ids = conn
        .prepare("SELECT id FROM notes")
        .and_then(|mut statement| {
            statement
                .query_map([], |row| row.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()
        })
        .map_err(|e| e.to_string())?;
    for note_id in note_ids {
        conn.execute(
            "UPDATE notes SET title = ?, etag = '' WHERE id = ?",
            rusqlite::params![crate::utils::note_title_from_path(&note_id), note_id],
        )
        .map_err(|e| e.to_string())?;
    }
    conn.execute("DELETE FROM indexed_files", [])
        .map_err(|e| e.to_string())?;
    tracing::info!("Set note titles to file names; next sync reindexes every note");
    Ok(())
}

fn migrate_priority_property_kinds(conn: &rusqlite::Connection) -> Result<(), String> {
    conn.execute(
        "UPDATE note_properties
         SET value_type = 'priority'
         WHERE value_type != 'priority'
           AND (
             lower(replace(replace(trim(key), '_', ' '), '-', ' ')) IN
               ('priority')
             OR lower(replace(replace(trim(key), '_', ' '), '-', ' ')) LIKE '% priority'
           )",
        [],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn db_path(space_root: &Path) -> Result<PathBuf, String> {
    Ok(paths::ensure_index_dir(space_root)?.join(glyph_paths::GLYPH_DB_NAME))
}

fn configure_wal(conn: &rusqlite::Connection) -> Result<(), String> {
    conn.pragma_update(None, "journal_mode", "WAL")
        .map_err(|e| e.to_string())?;
    conn.pragma_update(None, "journal_size_limit", WAL_SIZE_LIMIT_BYTES)
        .map_err(|e| e.to_string())?;
    conn.pragma_update(None, "synchronous", "NORMAL")
        .map_err(|e| e.to_string())?;

    let db_name = CString::new("main").map_err(|e| e.to_string())?;
    let mut persist_wal = 1i32;
    let rc = unsafe {
        rusqlite::ffi::sqlite3_file_control(
            conn.handle(),
            db_name.as_ptr(),
            rusqlite::ffi::SQLITE_FCNTL_PERSIST_WAL,
            (&mut persist_wal as *mut i32).cast(),
        )
    };

    if rc != rusqlite::ffi::SQLITE_OK {
        return Err(format!(
            "Failed to enable persistent WAL sidecar files: {}",
            rusqlite::ffi::code_to_str(rc)
        ));
    }

    Ok(())
}

fn connect(path: &Path) -> Result<rusqlite::Connection, String> {
    let conn = rusqlite::Connection::open(path).map_err(|e| e.to_string())?;
    configure_wal(&conn)?;
    Ok(conn)
}

fn open_or_make(path: &Path) -> Result<rusqlite::Connection, String> {
    let mut cache = schema_cache().lock().unwrap_or_else(|p| p.into_inner());
    let known = cache.get(path).copied();
    let is_sound = known.is_some_and(|known| {
        known.damage_reports == damage_reports() || known.repairs == MOST_REPAIRS
    });
    if is_sound && path.exists() {
        drop(cache);
        return connect(path);
    }
    let depth = known.map_or(Depth::Header, |_| Depth::EveryPage);
    let is_damaged = path.exists() && is_damaged(path, depth);
    if is_damaged {
        tracing::warn!(path = %path.display(), "the note index is damaged, building a new one");
        path.parent().map(paths::remove_db_in);
    }
    let is_new = !path.exists();
    let conn = connect(path)?;
    ensure_schema(&conn)?;
    migrate_if_needed(&conn)?;
    let repairs = known.map_or(0, |known| known.repairs) + u8::from(is_damaged);
    let damage_reports = damage_reports();
    let made = Known {
        damage_reports,
        repairs,
    };
    cache.insert(path.to_path_buf(), made);
    drop(cache);
    if known.is_some() && is_new {
        ask_for_refill(path);
    }
    Ok(conn)
}

pub fn open_db(space_root: &Path) -> Result<rusqlite::Connection, String> {
    listen();
    let path = db_path(space_root)?;
    let before = damage_reports();
    open_or_make(&path).or_else(|error| match damage_reports() == before {
        true => Err(error),
        false => open_or_make(&path),
    })
}

pub fn reset_schema_cache() {
    let mut cache = schema_cache().lock().unwrap_or_else(|p| p.into_inner());
    cache.clear();
}

pub fn resolve_title_to_id(
    conn: &rusqlite::Connection,
    title: &str,
) -> Result<Option<String>, String> {
    let mut stmt = conn
        .prepare("SELECT id FROM notes WHERE title = ? COLLATE NOCASE LIMIT 2")
        .map_err(|e| e.to_string())?;
    let mut rows = stmt.query([title]).map_err(|e| e.to_string())?;
    let first: Option<String> = match rows.next().map_err(|e| e.to_string())? {
        None => None,
        Some(r) => Some(r.get(0).map_err(|e| e.to_string())?),
    };
    let second = rows.next().map_err(|e| e.to_string())?;
    if first.is_some() && second.is_none() {
        Ok(first)
    } else {
        Ok(None)
    }
}

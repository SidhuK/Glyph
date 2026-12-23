#[cfg(test)]
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

use crate::diagnostics::{contained, Panicked};
use crate::utils::{self, file_timestamp_strings_if_exists};

use super::checklists::reindex_note_checklist_items;
use super::db::open_db;
use super::frontmatter::{preview_from_markdown, split_frontmatter};
use super::helpers::{path_to_slash_string, sha256_hex, should_skip_entry};
use super::links::parse_outgoing_links;
use super::properties::{delete_note_properties, reindex_note_properties};
use super::relationships::{
    delete_note_relationships, ensure_note_relationships_indexed, insert_note_relationships,
    parse_frontmatter_relationships, reindex_note_relationships, FrontmatterRelationship,
};
use super::relink::{insert_links, notes_naming, relink};
use super::search_text::delete_search_text;
use super::tags::{
    expand_indexed_people, expand_indexed_tags, parse_all_tags, parse_inline_people,
};
use super::types::IndexRebuildResult;

static PEOPLE_MENTIONS_AS_TAGS_ENABLED: AtomicBool = AtomicBool::new(false);

#[cfg(test)]
pub(crate) fn people_mentions_as_tags_test_lock() -> MutexGuard<'static, ()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(())).lock().unwrap()
}

pub fn set_people_mentions_as_tags_enabled(enabled: bool) {
    PEOPLE_MENTIONS_AS_TAGS_ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn people_mentions_as_tags_enabled() -> bool {
    PEOPLE_MENTIONS_AS_TAGS_ENABLED.load(Ordering::Relaxed)
}

fn fts_body_with_frontmatter(markdown: &str) -> String {
    let (yaml, body) = split_frontmatter(markdown);
    if yaml.is_empty() {
        body.to_string()
    } else if body.is_empty() {
        yaml.to_string()
    } else {
        format!("{yaml}\n{body}")
    }
}

fn collect_markdown_files(space_root: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    let mut stack: Vec<PathBuf> = vec![space_root.to_path_buf()];

    while let Some(dir) = stack.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for entry in entries {
            let entry = match entry {
                Ok(e) => e,
                Err(_) => continue,
            };
            let name = entry.file_name();
            if should_skip_entry(&name) {
                continue;
            }
            let path = entry.path();
            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };
            if meta.is_dir() {
                stack.push(path);
                continue;
            }
            if !meta.is_file() {
                continue;
            }
            if !utils::is_markdown_path(&path) {
                continue;
            }
            let rel = match path.strip_prefix(space_root) {
                Ok(r) => r,
                Err(_) => continue,
            };
            let rel_s = path_to_slash_string(rel);
            if rel_s.is_empty() {
                continue;
            }
            out.push((rel_s, path));
        }
    }

    out.sort_by_key(|a| a.0.to_lowercase());
    Ok(out)
}

fn file_fingerprint(path: &Path) -> Result<(i64, i64), String> {
    let metadata = std::fs::metadata(path).map_err(|e| e.to_string())?;
    let modified_ns = metadata
        .modified()
        .ok()
        .and_then(|modified| modified.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_nanos().min(i64::MAX as u128) as i64)
        .unwrap_or_default();
    let size = metadata.len().min(i64::MAX as u64) as i64;
    Ok((modified_ns, size))
}

pub(crate) fn is_indexed_as_on_disk(
    conn: &rusqlite::Connection,
    note_id: &str,
    file_path: &Path,
) -> bool {
    let indexed = conn.query_row(
        "SELECT modified_ns, size FROM indexed_files WHERE path = ?",
        [note_id],
        |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
    );
    indexed.ok() == file_fingerprint(file_path).ok()
}

fn read_indexable(note_id: &str, path: &Path) -> Option<String> {
    std::fs::read_to_string(path)
        .inspect_err(|error| tracing::warn!(%note_id, %error, "a note could not be indexed"))
        .ok()
}

fn record_file_fingerprint(
    conn: &rusqlite::Connection,
    note_id: &str,
    markdown: &str,
    file_path: &Path,
) -> Result<(), String> {
    let (modified_ns, _) = file_fingerprint(file_path)?;
    let size = markdown.len() as i64;
    conn.execute(
        "INSERT OR REPLACE INTO indexed_files(path, modified_ns, size) VALUES(?, ?, ?)",
        rusqlite::params![note_id, modified_ns, size],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn index_note(space_root: &Path, note_id: &str, markdown: &str) -> Result<(), String> {
    let conn = open_db(space_root)?;
    let file_path = space_root.join(note_id);
    index_note_with_conn(&conn, note_id, markdown, &file_path)
}

pub(crate) fn index_note_with_conn(
    conn: &rusqlite::Connection,
    note_id: &str,
    markdown: &str,
    file_path: &Path,
) -> Result<(), String> {
    match index_or_leave_out(conn, note_id, markdown, file_path)? {
        true => Ok(()),
        false => Err(Panicked.into()),
    }
}

fn index_or_leave_out(
    conn: &rusqlite::Connection,
    note_id: &str,
    markdown: &str,
    file_path: &Path,
) -> Result<bool, String> {
    match contained(|| store_note(conn, note_id, markdown, file_path)) {
        Ok(stored) => stored.map(|()| true),
        Err(Panicked) => {
            report_left_out(note_id);
            remove_note_with_conn(conn, note_id).map(|()| false)
        }
    }
}

fn report_left_out(note_id: &str) {
    tracing::error!(%note_id, "reading this note panicked, so it is left out of the index");
}

fn store_note(
    conn: &rusqlite::Connection,
    note_id: &str,
    markdown: &str,
    file_path: &Path,
) -> Result<(), String> {
    #[cfg(test)]
    tests::panic_if_asked(markdown);
    let etag = sha256_hex(markdown.as_bytes());
    let existing_etag: Option<String> = conn
        .query_row(
            "SELECT etag FROM notes WHERE id = ? LIMIT 1",
            [note_id],
            |row| row.get(0),
        )
        .ok();
    if existing_etag.as_deref() == Some(etag.as_str()) {
        ensure_note_relationships_indexed(conn, note_id, markdown)?;
        refresh_indexed_timestamps_if_needed(conn, note_id, file_path)?;
        record_file_fingerprint(conn, note_id, markdown, file_path)?;
        return Ok(());
    }

    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;

    let title = utils::note_title_from_path(note_id);
    let (created, updated) = utils::file_timestamp_strings(file_path);
    let preview = preview_from_markdown(markdown);
    let rel_path = note_id.to_string();
    let (checklist_total, checklist_completed) =
        reindex_note_checklist_items(&tx, note_id, markdown)?;
    let was_indexed: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM notes WHERE id = ?)",
            [note_id],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;

    tx.execute(
        "INSERT OR REPLACE INTO notes(id, title, created, updated, path, etag, preview, checklist_total, checklist_completed) VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?)",
        rusqlite::params![
            note_id,
            title,
            created,
            updated,
            rel_path,
            etag,
            preview,
            checklist_total,
            checklist_completed
        ],
    )
    .map_err(|e| e.to_string())?;

    let waiting = match was_indexed {
        true => Vec::new(),
        false => notes_naming(&tx, note_id)?,
    };

    if was_indexed {
        delete_search_text(&tx, note_id).map_err(|e| e.to_string())?;
    }
    let body = fts_body_with_frontmatter(markdown);
    tx.execute(
        "INSERT INTO notes_fts(id, title, body) VALUES(?, ?, ?)",
        rusqlite::params![note_id, title, body],
    )
    .map_err(|e| e.to_string())?;

    tx.execute("DELETE FROM links WHERE from_id = ?", [note_id])
        .map_err(|e| e.to_string())?;

    tx.execute("DELETE FROM tags WHERE note_id = ?", [note_id])
        .map_err(|e| e.to_string())?;

    let people_tags = if people_mentions_as_tags_enabled() {
        expand_indexed_people(&parse_inline_people(markdown))
    } else {
        Vec::new()
    };
    for tag in expand_indexed_tags(&parse_all_tags(markdown))
        .into_iter()
        .chain(people_tags)
    {
        tx.execute(
            "INSERT OR IGNORE INTO tags(note_id, tag, is_explicit) VALUES(?, ?, ?)",
            rusqlite::params![note_id, tag.tag, if tag.is_explicit { 1 } else { 0 }],
        )
        .map_err(|e| e.to_string())?;
    }
    if let Err(error) = reindex_note_properties(&tx, note_id, markdown) {
        tracing::warn!(
            note_id = note_id,
            rel_path = rel_path,
            error = %error,
            "Skipping note property indexing after frontmatter parse error"
        );
    }
    reindex_note_relationships(&tx, note_id, markdown)?;

    let (to_ids, to_titles) = parse_outgoing_links(note_id, markdown);
    insert_links(&tx, note_id, to_ids, to_titles)?;
    if !was_indexed {
        relink(&tx, &title, &waiting)?;
    }

    record_file_fingerprint(&tx, note_id, markdown, file_path)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

fn refresh_indexed_timestamps_if_needed(
    conn: &rusqlite::Connection,
    note_id: &str,
    file_path: &Path,
) -> Result<(), String> {
    let Some((created, updated)) = file_timestamp_strings_if_exists(file_path) else {
        return Ok(());
    };

    let existing: Option<(String, String)> = conn
        .query_row(
            "SELECT created, updated FROM notes WHERE id = ? LIMIT 1",
            [note_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .ok();

    let Some((existing_created, existing_updated)) = existing else {
        return Ok(());
    };

    if existing_created == created && existing_updated == updated {
        return Ok(());
    }

    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE notes SET created = ?, updated = ? WHERE id = ?",
        rusqlite::params![created, updated, note_id],
    )
    .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn remove_note(space_root: &Path, note_id: &str) -> Result<(), String> {
    let conn = open_db(space_root)?;
    remove_note_with_conn(&conn, note_id)
}

pub(crate) fn remove_note_with_conn(
    conn: &rusqlite::Connection,
    note_id: &str,
) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let waiting = notes_naming(&tx, note_id)?;
    let was_indexed = tx
        .execute("DELETE FROM notes WHERE id = ?", [note_id])
        .map_err(|e| e.to_string())?
        > 0;
    if was_indexed {
        delete_search_text(&tx, note_id).map_err(|e| e.to_string())?;
    }
    tx.execute("DELETE FROM links WHERE from_id = ?", [note_id])
        .map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM tags WHERE note_id = ?", [note_id])
        .map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM checklist_items WHERE note_id = ?", [note_id])
        .map_err(|e| e.to_string())?;
    delete_note_properties(&tx, note_id)?;
    delete_note_relationships(&tx, note_id)?;
    relink(&tx, &utils::note_title_from_path(note_id), &waiting)?;
    tx.execute("DELETE FROM indexed_files WHERE path = ?", [note_id])
        .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

type NoteLinks = (HashSet<String>, HashSet<String>);

fn store_new_note(
    conn: &rusqlite::Connection,
    rel: &str,
    path: &Path,
    markdown: &str,
) -> Result<(NoteLinks, Vec<FrontmatterRelationship>), String> {
    #[cfg(test)]
    tests::panic_if_asked(markdown);
    let title = utils::note_title_from_path(rel);
    let (created, updated) = utils::file_timestamp_strings(path);
    let etag = sha256_hex(markdown.as_bytes());
    let preview = preview_from_markdown(markdown);
    let (checklist_total, checklist_completed) = reindex_note_checklist_items(conn, rel, markdown)?;

    conn.execute(
        "INSERT OR REPLACE INTO notes(id, title, created, updated, path, etag, preview, checklist_total, checklist_completed) VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?)",
        rusqlite::params![
            rel,
            title,
            created,
            updated,
            rel,
            etag,
            preview,
            checklist_total,
            checklist_completed
        ],
    )
    .map_err(|e| e.to_string())?;

    let body = fts_body_with_frontmatter(markdown);
    conn.execute(
        "INSERT INTO notes_fts(id, title, body) VALUES(?, ?, ?)",
        rusqlite::params![rel, title, body],
    )
    .map_err(|e| e.to_string())?;

    let people_tags = if people_mentions_as_tags_enabled() {
        expand_indexed_people(&parse_inline_people(markdown))
    } else {
        Vec::new()
    };
    for tag in expand_indexed_tags(&parse_all_tags(markdown))
        .into_iter()
        .chain(people_tags)
    {
        conn.execute(
            "INSERT OR IGNORE INTO tags(note_id, tag, is_explicit) VALUES(?, ?, ?)",
            rusqlite::params![rel, tag.tag, if tag.is_explicit { 1 } else { 0 }],
        )
        .map_err(|e| e.to_string())?;
    }
    if let Err(error) = reindex_note_properties(conn, rel, markdown) {
        tracing::warn!(
            note_id = rel,
            rel_path = rel,
            error = %error,
            "Skipping note property indexing during rebuild after frontmatter parse error"
        );
    }
    record_file_fingerprint(conn, rel, markdown, path)?;
    Ok((
        parse_outgoing_links(rel, markdown),
        parse_frontmatter_relationships(markdown),
    ))
}

pub fn rebuild_with_progress<F>(
    space_root: &Path,
    mut on_progress: F,
) -> Result<IndexRebuildResult, String>
where
    F: FnMut(usize, usize),
{
    let mut conn = open_db(space_root)?;
    let mut tx = conn.transaction().map_err(|e| e.to_string())?;

    tx.execute("DELETE FROM notes", [])
        .map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM notes_fts", [])
        .map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM links", [])
        .map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM tags", [])
        .map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM note_properties", [])
        .map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM note_relationships", [])
        .map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM indexed_files", [])
        .map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM checklist_items", [])
        .map_err(|e| e.to_string())?;

    let note_paths = collect_markdown_files(space_root)?;
    let mut link_data = Vec::with_capacity(note_paths.len());
    let mut relationship_data = Vec::with_capacity(note_paths.len());
    let count = note_paths.len();
    on_progress(0, count);

    for (index, (rel, path)) in note_paths.iter().enumerate() {
        let Some(markdown) = read_indexable(rel, path) else {
            continue;
        };

        let note = tx.savepoint().map_err(|e| e.to_string())?;
        let stored = contained(|| store_new_note(&note, rel, path, &markdown));
        let Ok(stored) = stored else {
            report_left_out(rel);
            continue;
        };
        let (links, relationships) = stored?;
        note.commit().map_err(|e| e.to_string())?;
        link_data.push((rel.clone(), links));
        relationship_data.push((rel.clone(), relationships));
        if index + 1 < count {
            on_progress(index + 1, count);
        }
    }

    for (rel, (to_ids, to_titles)) in link_data {
        insert_links(&tx, &rel, to_ids, to_titles)?;
    }

    for (rel, relationships) in relationship_data {
        insert_note_relationships(&tx, &rel, relationships)?;
    }

    tx.commit().map_err(|e| e.to_string())?;
    on_progress(count, count);
    Ok(IndexRebuildResult { indexed: count })
}

pub fn sync<F>(space_root: &Path, mut on_progress: F) -> Result<IndexRebuildResult, String>
where
    F: FnMut(usize, usize),
{
    let conn = open_db(space_root)?;
    let tracked = {
        let mut statement = conn
            .prepare("SELECT path, modified_ns, size FROM indexed_files")
            .map_err(|e| e.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    (row.get::<_, i64>(1)?, row.get::<_, i64>(2)?),
                ))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<HashMap<_, _>, _>>()
            .map_err(|e| e.to_string())?;
        rows
    };
    if tracked.is_empty() {
        drop(conn);
        return rebuild_with_progress(space_root, on_progress);
    }

    let note_paths = collect_markdown_files(space_root)?;
    let disk_paths = note_paths
        .iter()
        .map(|(path, _)| path.as_str())
        .collect::<HashSet<_>>();
    let removed = tracked
        .keys()
        .filter(|path| !disk_paths.contains(path.as_str()))
        .cloned()
        .collect::<Vec<_>>();
    let total = note_paths.len() + removed.len();
    let mut indexed = 0;
    on_progress(0, total);

    for (position, (note_id, path)) in note_paths.iter().enumerate() {
        if tracked.get(note_id) != file_fingerprint(path).ok().as_ref() {
            if let Some(markdown) = read_indexable(note_id, path) {
                if index_or_leave_out(&conn, note_id, &markdown, path)? {
                    indexed += 1;
                }
            }
        }
        on_progress(position + 1, total);
    }

    drop(conn);
    for (offset, note_id) in removed.iter().enumerate() {
        remove_note(space_root, note_id)?;
        indexed += 1;
        on_progress(note_paths.len() + offset + 1, total);
    }

    Ok(IndexRebuildResult { indexed })
}

#[cfg(test)]
pub(crate) use tests::TempSpace;

#[cfg(test)]
mod tests {
    use super::index_note;
    use crate::index::db::open_db;
    use crate::index::paths;
    use std::path::{Path, PathBuf};
    use std::thread;
    use std::time::Duration;

    pub(crate) struct TempSpace {
        root: PathBuf,
    }

    impl TempSpace {
        pub(crate) fn new() -> Self {
            let root =
                std::env::temp_dir().join(format!("glyph-indexer-test-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&root).expect("temp space should be created");
            Self { root }
        }

        pub(crate) fn path(&self) -> &Path {
            &self.root
        }
    }

    impl Drop for TempSpace {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn refreshes_indexed_timestamps_when_mtime_changes_without_content_changes() {
        let _guard = paths::test_index_root_lock();
        let temp_space = TempSpace::new();
        let root = temp_space.path();
        let index_root =
            std::env::temp_dir().join(format!("glyph-indexer-index-root-{}", uuid::Uuid::new_v4()));
        paths::init_test_index_root(index_root);
        paths::register_space(root).expect("space should register");

        let note_id = "Projects/Idle Churn.md";
        let markdown = "- [ ] Keep index stable\n";
        let note_path = root.join(note_id);
        let note_dir = note_path.parent().expect("note path should have parent");
        std::fs::create_dir_all(note_dir).expect("note dir should be created");
        std::fs::write(&note_path, markdown).expect("note file should be written");

        index_note(root, note_id, markdown).expect("first index should succeed");

        let conn = open_db(root).expect("db should open");
        let first_updated: String = conn
            .query_row("SELECT updated FROM notes WHERE id = ?", [note_id], |row| {
                row.get(0)
            })
            .expect("note row should exist");
        let first_etag: String = conn
            .query_row("SELECT etag FROM notes WHERE id = ?", [note_id], |row| {
                row.get(0)
            })
            .expect("note row should exist");
        drop(conn);

        thread::sleep(Duration::from_millis(1100));
        std::fs::write(&note_path, markdown).expect("note file should be rewritten");
        index_note(root, note_id, markdown).expect("second index should succeed");

        let conn = open_db(root).expect("db should reopen");
        let second_updated: String = conn
            .query_row("SELECT updated FROM notes WHERE id = ?", [note_id], |row| {
                row.get(0)
            })
            .expect("note row should still exist");
        let second_etag: String = conn
            .query_row("SELECT etag FROM notes WHERE id = ?", [note_id], |row| {
                row.get(0)
            })
            .expect("note row should still exist");

        assert_ne!(second_updated, first_updated);
        assert_eq!(second_etag, first_etag);
    }

    #[test]
    fn one_unreadable_note_does_not_hide_the_others() {
        let _guard = paths::test_index_root_lock();
        let temp_space = TempSpace::new();
        let root = temp_space.path();
        paths::init_test_index_root(root.join(".index"));
        std::fs::write(root.join("a.md"), "# A").unwrap();
        std::fs::write(root.join("b.md"), [b'#', 0xff, 0xfe]).unwrap();
        let ids = || {
            let conn = open_db(root).unwrap();
            let mut statement = conn.prepare("SELECT id FROM notes ORDER BY id").unwrap();
            let rows = statement.query_map([], |row| row.get::<_, String>(0));
            rows.unwrap().collect::<Result<Vec<_>, _>>().unwrap()
        };
        super::sync(root, |_, _| {}).unwrap();
        assert_eq!(ids(), ["a.md"]);
        std::fs::write(root.join("c.md"), "# C").unwrap();
        super::sync(root, |_, _| {}).unwrap();
        assert_eq!(ids(), ["a.md", "c.md"]);
    }

    const PANICS: &str = "this note makes the index panic";

    pub(super) fn panic_if_asked(markdown: &str) {
        assert!(!markdown.contains(PANICS), "a test asked for a panic");
    }

    #[test]
    fn a_note_that_makes_the_index_panic_is_left_out_every_time() {
        let _guard = paths::test_index_root_lock();
        let temp_space = TempSpace::new();
        let root = temp_space.path();
        paths::init_test_index_root(root.join(".index"));
        let write = |note: &str, text: &str| std::fs::write(root.join(note), text).unwrap();
        write("a.md", "# A");
        write("b.md", PANICS);
        write("c.md", "[[b]]");
        let ids = || {
            let conn = open_db(root).unwrap();
            let mut statement = conn.prepare("SELECT id FROM notes ORDER BY id").unwrap();
            let rows = statement.query_map([], |row| row.get::<_, String>(0));
            rows.unwrap().collect::<Result<Vec<_>, _>>().unwrap()
        };
        for _ in 0..2 {
            super::sync(root, |_, _| {}).unwrap();
            assert_eq!(ids(), ["a.md", "c.md"]);
        }
        write("a.md", PANICS);
        write("b.md", "# Repaired");
        assert_eq!(super::sync(root, |_, _| {}).unwrap().indexed, 1);
        assert_eq!(ids(), ["b.md", "c.md"]);
        assert!(index_note(root, "c.md", PANICS).is_err());
        assert_eq!(ids(), ["b.md"]);
    }

    #[test]
    fn a_note_changed_while_it_was_indexed_is_indexed_again() {
        let _guard = paths::test_index_root_lock();
        let temp_space = TempSpace::new();
        let root = temp_space.path();
        paths::init_test_index_root(root.join(".index"));
        std::fs::write(root.join("a.md"), "theirs, on disk").unwrap();
        index_note(root, "a.md", "mine").unwrap();
        assert_eq!(super::sync(root, |_, _| {}).unwrap().indexed, 1);
        assert_eq!(super::sync(root, |_, _| {}).unwrap().indexed, 0);
    }

    #[test]
    fn a_damaged_or_deleted_index_is_built_again() {
        let _guard = paths::test_index_root_lock();
        let temp_space = TempSpace::new();
        let root = temp_space.path();
        paths::init_test_index_root(root.join(".index"));
        std::fs::write(root.join("a.md"), "# A").unwrap();
        let sync = || super::sync(root, |_, _| {}).map(|result| result.indexed);
        assert_eq!(sync(), Ok(1));
        let database = crate::index::db::db_path(root).unwrap();
        std::fs::remove_file(&database).unwrap();
        assert_eq!(sync(), Ok(1));
        std::fs::write(&database, "not a database at all, only text".repeat(400)).unwrap();
        crate::index::db::reset_schema_cache();
        assert_eq!(sync(), Ok(1));
        std::fs::write(root.join(".index/spaces.json"), "{ broken").unwrap();
        assert_eq!(sync(), Ok(0));
    }
}

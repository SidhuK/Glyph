#[cfg(test)]
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

use serde_yaml::Value;

use crate::utils::{
    self, file_timestamp_strings_if_exists, timestamp_strings_from_metadata,
};

use super::checklists::{
    insert_parsed_checklist_items, parse_note_checklist_items, ParsedNoteChecklists,
};
use super::db::{open_db, resolve_title_to_id};
use super::frontmatter::{preview_from_markdown, split_frontmatter};
use super::helpers::{path_to_slash_string, sha256_hex, should_skip_entry};
use super::links::parse_outgoing_links;
use super::properties::{
    delete_note_properties, insert_parsed_properties, parse_properties_from_mapping, ParsedProperty,
};
use super::relationships::{
    delete_note_relationships, ensure_note_relationships_indexed, insert_note_relationships,
    insert_note_relationships_with_resolver, parse_relationships_from_mapping,
    FrontmatterRelationship,
};
use super::tags::{
    expand_indexed_people, expand_indexed_tags, parse_all_tags, parse_inline_people, IndexedTag,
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

fn fts_body_with_frontmatter(yaml: &str, body: &str) -> String {
    if yaml.is_empty() {
        body.to_string()
    } else if body.is_empty() {
        yaml.to_string()
    } else {
        let mut out = String::with_capacity(yaml.len() + 1 + body.len());
        out.push_str(yaml);
        out.push('\n');
        out.push_str(body);
        out
    }
}

fn fingerprint_from_metadata(metadata: &std::fs::Metadata) -> (i64, i64) {
    let modified_ns = metadata
        .modified()
        .ok()
        .and_then(|modified| modified.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_nanos().min(i64::MAX as u128) as i64)
        .unwrap_or_default();
    let size = metadata.len().min(i64::MAX as u64) as i64;
    (modified_ns, size)
}

fn file_fingerprint(path: &Path) -> Result<(i64, i64), String> {
    let metadata = std::fs::metadata(path).map_err(|e| e.to_string())?;
    Ok(fingerprint_from_metadata(&metadata))
}

struct DiscoveredMarkdownFile {
    rel: String,
    path: PathBuf,
    metadata: std::fs::Metadata,
    fingerprint: (i64, i64),
}

fn collect_markdown_files_with_meta(
    space_root: &Path,
    sorted: bool,
) -> Result<Vec<DiscoveredMarkdownFile>, String> {
    let mut out: Vec<DiscoveredMarkdownFile> = Vec::new();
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
            let fingerprint = fingerprint_from_metadata(&meta);
            out.push(DiscoveredMarkdownFile {
                rel: rel_s,
                path,
                metadata: meta,
                fingerprint,
            });
        }
    }

    if sorted {
        out.sort_by_cached_key(|entry| entry.rel.to_lowercase());
    }
    Ok(out)
}

struct ParsedIndexNote {
    rel: String,
    title: String,
    created: String,
    updated: String,
    etag: String,
    preview: String,
    fts_body: String,
    tags: Vec<IndexedTag>,
    properties: Result<Vec<ParsedProperty>, String>,
    relationships: Vec<FrontmatterRelationship>,
    to_ids: HashSet<String>,
    to_titles: HashSet<String>,
    checklists: ParsedNoteChecklists,
    fingerprint: (i64, i64),
}

fn parse_note_for_index(
    rel: &str,
    markdown: &str,
    created: String,
    updated: String,
    fingerprint: (i64, i64),
    people_tags_enabled: bool,
) -> Result<ParsedIndexNote, String> {
    let title = utils::note_title_from_path(rel);
    let etag = sha256_hex(markdown.as_bytes());
    let (yaml, body) = split_frontmatter(markdown);
    let preview = preview_from_markdown(markdown);
    let fts_body = fts_body_with_frontmatter(yaml, body);
    let checklists = parse_note_checklist_items(markdown)?;

    let mut tags = expand_indexed_tags(&parse_all_tags(markdown));
    if people_tags_enabled {
        tags.extend(expand_indexed_people(&parse_inline_people(markdown)));
    }

    let (properties, relationships) = if yaml.trim().is_empty() {
        (Ok(Vec::new()), Vec::new())
    } else {
        match serde_yaml::from_str::<Value>(yaml) {
            Ok(value) => match value.as_mapping() {
                Some(mapping) => (
                    parse_properties_from_mapping(mapping),
                    parse_relationships_from_mapping(mapping),
                ),
                None => (Ok(Vec::new()), Vec::new()),
            },
            Err(error) => (Err(error.to_string()), Vec::new()),
        }
    };

    let (to_ids, to_titles) = parse_outgoing_links(rel, markdown);

    Ok(ParsedIndexNote {
        rel: rel.to_string(),
        title,
        created,
        updated,
        etag,
        preview,
        fts_body,
        tags,
        properties,
        relationships,
        to_ids,
        to_titles,
        checklists,
        fingerprint,
    })
}

fn parse_files_parallel(
    files: &[DiscoveredMarkdownFile],
    people_tags_enabled: bool,
) -> Result<Vec<ParsedIndexNote>, String> {
    if files.is_empty() {
        return Ok(Vec::new());
    }
    let worker_count = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .min(files.len());
    if worker_count <= 1 || files.len() < 16 {
        let mut out = Vec::with_capacity(files.len());
        for file in files {
            let markdown = std::fs::read_to_string(&file.path).map_err(|e| e.to_string())?;
            let (created, updated) = timestamp_strings_from_metadata(&file.metadata);
            out.push(parse_note_for_index(
                &file.rel,
                &markdown,
                created,
                updated,
                file.fingerprint,
                people_tags_enabled,
            )?);
        }
        return Ok(out);
    }

    let chunk_size = files.len().div_ceil(worker_count);
    let mut results: Vec<Result<Vec<ParsedIndexNote>, String>> = Vec::with_capacity(worker_count);
    std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(worker_count);
        for chunk in files.chunks(chunk_size) {
            handles.push(scope.spawn(move || {
                let mut local = Vec::with_capacity(chunk.len());
                for file in chunk {
                    let markdown =
                        std::fs::read_to_string(&file.path).map_err(|e| e.to_string())?;
                    let (created, updated) = timestamp_strings_from_metadata(&file.metadata);
                    local.push(parse_note_for_index(
                        &file.rel,
                        &markdown,
                        created,
                        updated,
                        file.fingerprint,
                        people_tags_enabled,
                    )?);
                }
                Ok::<Vec<ParsedIndexNote>, String>(local)
            }));
        }
        for handle in handles {
            results.push(
                handle
                    .join()
                    .map_err(|_| "indexer worker thread panicked".to_string())?,
            );
        }
        Ok::<(), String>(())
    })?;

    let mut out = Vec::with_capacity(files.len());
    for chunk_res in results {
        out.extend(chunk_res?);
    }
    Ok(out)
}

fn delete_fts_row(
    tx: &rusqlite::Transaction<'_>,
    note_id: &str,
    existing_rowid: Option<i64>,
) -> Result<(), String> {
    if let Some(rowid) = existing_rowid {
        let mut stmt = tx
            .prepare_cached("DELETE FROM notes_fts WHERE rowid = ? AND id = ?")
            .map_err(|e| e.to_string())?;
        let changed = stmt
            .execute(rusqlite::params![rowid, note_id])
            .map_err(|e| e.to_string())?;
        if changed > 0 {
            return Ok(());
        }
    }
    let mut fallback = tx
        .prepare_cached("DELETE FROM notes_fts WHERE id = ?")
        .map_err(|e| e.to_string())?;
    fallback.execute([note_id]).map_err(|e| e.to_string())?;
    Ok(())
}

fn record_file_fingerprint_values(
    conn: &rusqlite::Connection,
    note_id: &str,
    fingerprint: (i64, i64),
) -> Result<(), String> {
    let mut stmt = conn
        .prepare_cached(
            "INSERT OR REPLACE INTO indexed_files(path, modified_ns, size) VALUES(?, ?, ?)",
        )
        .map_err(|e| e.to_string())?;
    stmt.execute(rusqlite::params![note_id, fingerprint.0, fingerprint.1])
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn record_file_fingerprint(
    conn: &rusqlite::Connection,
    note_id: &str,
    file_path: &Path,
) -> Result<(), String> {
    let fingerprint = file_fingerprint(file_path)?;
    record_file_fingerprint_values(conn, note_id, fingerprint)
}

fn link_kind_for_id(to_id: &str) -> &'static str {
    if utils::is_markdown_path(Path::new(to_id)) {
        "note"
    } else {
        "file"
    }
}

fn upsert_parsed_note_in_tx(
    tx: &rusqlite::Transaction<'_>,
    parsed: &ParsedIndexNote,
) -> Result<(), String> {
    let existing_rowid: Option<i64> = {
        let mut stmt = tx
            .prepare_cached("SELECT rowid FROM notes WHERE id = ? LIMIT 1")
            .map_err(|e| e.to_string())?;
        stmt.query_row([&parsed.rel], |row| row.get(0)).ok()
    };

    {
        let mut del = tx
            .prepare_cached("DELETE FROM checklist_items WHERE note_id = ?")
            .map_err(|e| e.to_string())?;
        del.execute([&parsed.rel]).map_err(|e| e.to_string())?;
    }
    insert_parsed_checklist_items(tx, &parsed.rel, &parsed.checklists)?;

    {
        let mut stmt = tx
            .prepare_cached(
                "INSERT INTO notes(id, title, created, updated, path, etag, preview, checklist_total, checklist_completed)
                 VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?)
                 ON CONFLICT(id) DO UPDATE SET
                   title = excluded.title,
                   created = excluded.created,
                   updated = excluded.updated,
                   path = excluded.path,
                   etag = excluded.etag,
                   preview = excluded.preview,
                   checklist_total = excluded.checklist_total,
                   checklist_completed = excluded.checklist_completed",
            )
            .map_err(|e| e.to_string())?;
        stmt.execute(rusqlite::params![
            parsed.rel,
            parsed.title,
            parsed.created,
            parsed.updated,
            parsed.rel,
            parsed.etag,
            parsed.preview,
            parsed.checklists.total,
            parsed.checklists.completed
        ])
        .map_err(|e| e.to_string())?;
    }

    delete_fts_row(tx, &parsed.rel, existing_rowid)?;

    {
        let mut stmt = tx
            .prepare_cached("INSERT INTO notes_fts(id, title, body) VALUES(?, ?, ?)")
            .map_err(|e| e.to_string())?;
        stmt.execute(rusqlite::params![parsed.rel, parsed.title, parsed.fts_body])
            .map_err(|e| e.to_string())?;
    }

    {
        let mut stmt = tx
            .prepare_cached("DELETE FROM links WHERE from_id = ?")
            .map_err(|e| e.to_string())?;
        stmt.execute([&parsed.rel]).map_err(|e| e.to_string())?;
    }

    {
        let mut stmt = tx
            .prepare_cached("DELETE FROM tags WHERE note_id = ?")
            .map_err(|e| e.to_string())?;
        stmt.execute([&parsed.rel]).map_err(|e| e.to_string())?;
    }

    if !parsed.tags.is_empty() {
        let mut stmt = tx
            .prepare_cached(
                "INSERT OR IGNORE INTO tags(note_id, tag, is_explicit) VALUES(?, ?, ?)",
            )
            .map_err(|e| e.to_string())?;
        for tag in &parsed.tags {
            stmt.execute(rusqlite::params![
                parsed.rel,
                tag.tag,
                if tag.is_explicit { 1 } else { 0 }
            ])
            .map_err(|e| e.to_string())?;
        }
    }

    delete_note_properties(tx, &parsed.rel)?;
    match &parsed.properties {
        Ok(props) => insert_parsed_properties(tx, &parsed.rel, props)?,
        Err(error) => {
            tracing::warn!(
                note_id = parsed.rel,
                rel_path = parsed.rel,
                error = %error,
                "Skipping note property indexing after frontmatter parse error"
            );
        }
    }

    delete_note_relationships(tx, &parsed.rel)?;
    if !parsed.relationships.is_empty() {
        insert_note_relationships(tx, &parsed.rel, parsed.relationships.clone())?;
    }

    let mut inserted = HashSet::<(Option<String>, Option<String>, &'static str)>::new();
    for to_id in &parsed.to_ids {
        let kind = link_kind_for_id(to_id);
        inserted.insert((Some(to_id.clone()), None, kind));
    }
    for to_title in &parsed.to_titles {
        if let Some(to_id) = resolve_title_to_id(tx, to_title)? {
            inserted.insert((Some(to_id), None, "note"));
        } else {
            inserted.insert((None, Some(to_title.clone()), "wikilink"));
        }
    }
    if !inserted.is_empty() {
        let mut stmt = tx
            .prepare_cached(
                "INSERT OR IGNORE INTO links(from_id, to_id, to_title, kind) VALUES(?, ?, ?, ?)",
            )
            .map_err(|e| e.to_string())?;
        for (to_id, to_title, kind) in inserted {
            stmt.execute(rusqlite::params![parsed.rel, to_id, to_title, kind])
                .map_err(|e| e.to_string())?;
        }
    }

    record_file_fingerprint_values(tx, &parsed.rel, parsed.fingerprint)?;
    Ok(())
}

fn remove_note_in_tx(tx: &rusqlite::Transaction<'_>, note_id: &str) -> Result<(), String> {
    let existing_rowid: Option<i64> = {
        let mut stmt = tx
            .prepare_cached("SELECT rowid FROM notes WHERE id = ? LIMIT 1")
            .map_err(|e| e.to_string())?;
        stmt.query_row([note_id], |row| row.get(0)).ok()
    };

    tx.prepare_cached("DELETE FROM notes WHERE id = ?")
        .map_err(|e| e.to_string())?
        .execute([note_id])
        .map_err(|e| e.to_string())?;

    delete_fts_row(tx, note_id, existing_rowid)?;

    tx.prepare_cached("DELETE FROM links WHERE from_id = ? OR to_id = ?")
        .map_err(|e| e.to_string())?
        .execute(rusqlite::params![note_id, note_id])
        .map_err(|e| e.to_string())?;

    tx.prepare_cached("DELETE FROM tags WHERE note_id = ?")
        .map_err(|e| e.to_string())?
        .execute([note_id])
        .map_err(|e| e.to_string())?;

    tx.prepare_cached("DELETE FROM checklist_items WHERE note_id = ?")
        .map_err(|e| e.to_string())?
        .execute([note_id])
        .map_err(|e| e.to_string())?;

    delete_note_properties(tx, note_id)?;
    delete_note_relationships(tx, note_id)?;

    tx.prepare_cached(
        "UPDATE note_relationships
         SET to_id = NULL, to_title = target_title
         WHERE to_id = ?",
    )
    .map_err(|e| e.to_string())?
    .execute([note_id])
    .map_err(|e| e.to_string())?;

    tx.prepare_cached("DELETE FROM indexed_files WHERE path = ?")
        .map_err(|e| e.to_string())?
        .execute([note_id])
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
    let etag = sha256_hex(markdown.as_bytes());
    let existing_etag: Option<String> = conn
        .prepare_cached("SELECT etag FROM notes WHERE id = ? LIMIT 1")
        .map_err(|e| e.to_string())?
        .query_row([note_id], |row| row.get(0))
        .ok();
    if existing_etag.as_deref() == Some(etag.as_str()) {
        ensure_note_relationships_indexed(conn, note_id, markdown)?;
        refresh_indexed_timestamps_if_needed(conn, note_id, file_path)?;
        record_file_fingerprint(conn, note_id, file_path)?;
        return Ok(());
    }

    let metadata = std::fs::metadata(file_path).ok();
    let (created, updated) = metadata
        .as_ref()
        .map(timestamp_strings_from_metadata)
        .unwrap_or_else(|| utils::file_timestamp_strings(file_path));
    let fingerprint = metadata
        .as_ref()
        .map(fingerprint_from_metadata)
        .unwrap_or((0, 0));

    let parsed = parse_note_for_index(
        note_id,
        markdown,
        created,
        updated,
        fingerprint,
        people_mentions_as_tags_enabled(),
    )?;

    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    upsert_parsed_note_in_tx(&tx, &parsed)?;
    if metadata.is_none() {
        record_file_fingerprint(&tx, note_id, file_path)?;
    }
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
        .prepare_cached("SELECT created, updated FROM notes WHERE id = ? LIMIT 1")
        .map_err(|e| e.to_string())?
        .query_row([note_id], |row| Ok((row.get(0)?, row.get(1)?)))
        .ok();

    let Some((existing_created, existing_updated)) = existing else {
        return Ok(());
    };

    if existing_created == created && existing_updated == updated {
        return Ok(());
    }

    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    tx.prepare_cached("UPDATE notes SET created = ?, updated = ? WHERE id = ?")
        .map_err(|e| e.to_string())?
        .execute(rusqlite::params![created, updated, note_id])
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
    remove_note_in_tx(&tx, note_id)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn rebuild_with_progress<F>(
    space_root: &Path,
    mut on_progress: F,
) -> Result<IndexRebuildResult, String>
where
    F: FnMut(usize, usize),
{
    let mut conn = open_db(space_root)?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;

    tx.execute_batch(
        "DELETE FROM notes;
         DELETE FROM notes_fts;
         DELETE FROM links;
         DELETE FROM tags;
         DELETE FROM note_properties;
         DELETE FROM note_relationships;
         DELETE FROM indexed_files;
         DELETE FROM checklist_items;",
    )
    .map_err(|e| e.to_string())?;

    let note_files = collect_markdown_files_with_meta(space_root, true)?;
    let count = note_files.len();
    on_progress(0, count);

    let people_tags_enabled = people_mentions_as_tags_enabled();
    let parsed_notes = parse_files_parallel(&note_files, people_tags_enabled)?;

    let mut title_map: HashMap<String, Option<String>> = HashMap::with_capacity(count);
    let mut newest_title_map: HashMap<String, (String, String)> = HashMap::with_capacity(count);
    for note in &parsed_notes {
        let key = note.title.to_lowercase();
        title_map
            .entry(key.clone())
            .and_modify(|existing| *existing = None)
            .or_insert_with(|| Some(note.rel.clone()));
        newest_title_map
            .entry(key)
            .and_modify(|(best_updated, best_rel)| {
                if note.updated > *best_updated {
                    *best_updated = note.updated.clone();
                    *best_rel = note.rel.clone();
                }
            })
            .or_insert_with(|| (note.updated.clone(), note.rel.clone()));
    }

    {
        let mut insert_note = tx
            .prepare_cached(
                "INSERT INTO notes(id, title, created, updated, path, etag, preview, checklist_total, checklist_completed)
                 VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .map_err(|e| e.to_string())?;
        let mut insert_fts = tx
            .prepare_cached("INSERT INTO notes_fts(rowid, id, title, body) VALUES(?, ?, ?, ?)")
            .map_err(|e| e.to_string())?;
        let mut insert_tag = tx
            .prepare_cached(
                "INSERT OR IGNORE INTO tags(note_id, tag, is_explicit) VALUES(?, ?, ?)",
            )
            .map_err(|e| e.to_string())?;
        let mut insert_fingerprint = tx
            .prepare_cached(
                "INSERT INTO indexed_files(path, modified_ns, size) VALUES(?, ?, ?)",
            )
            .map_err(|e| e.to_string())?;

        for (index, note) in parsed_notes.iter().enumerate() {
            insert_note
                .execute(rusqlite::params![
                    note.rel,
                    note.title,
                    note.created,
                    note.updated,
                    note.rel,
                    note.etag,
                    note.preview,
                    note.checklists.total,
                    note.checklists.completed
                ])
                .map_err(|e| e.to_string())?;
            let rowid = tx.last_insert_rowid();

            insert_fts
                .execute(rusqlite::params![rowid, note.rel, note.title, note.fts_body])
                .map_err(|e| e.to_string())?;

            for tag in &note.tags {
                insert_tag
                    .execute(rusqlite::params![
                        note.rel,
                        tag.tag,
                        if tag.is_explicit { 1 } else { 0 }
                    ])
                    .map_err(|e| e.to_string())?;
            }

            match &note.properties {
                Ok(props) => insert_parsed_properties(&tx, &note.rel, props)?,
                Err(error) => {
                    tracing::warn!(
                        note_id = note.rel,
                        rel_path = note.rel,
                        error = %error,
                        "Skipping note property indexing during rebuild after frontmatter parse error"
                    );
                }
            }

            insert_parsed_checklist_items(&tx, &note.rel, &note.checklists)?;

            insert_fingerprint
                .execute(rusqlite::params![
                    note.rel,
                    note.fingerprint.0,
                    note.fingerprint.1
                ])
                .map_err(|e| e.to_string())?;

            if index + 1 < count {
                on_progress(index + 1, count);
            }
        }
    }

    {
        let mut insert_link = tx
            .prepare_cached(
                "INSERT OR IGNORE INTO links(from_id, to_id, to_title, kind) VALUES(?, ?, ?, ?)",
            )
            .map_err(|e| e.to_string())?;
        let mut inserted = HashSet::<(Option<String>, Option<String>, &'static str)>::new();
        for note in &parsed_notes {
            inserted.clear();
            for to_id in &note.to_ids {
                inserted.insert((Some(to_id.clone()), None, link_kind_for_id(to_id)));
            }
            for to_title in &note.to_titles {
                let resolved = title_map
                    .get(&to_title.to_lowercase())
                    .and_then(|v| v.as_ref())
                    .cloned();
                if let Some(to_id) = resolved {
                    inserted.insert((Some(to_id), None, "note"));
                } else {
                    inserted.insert((None, Some(to_title.clone()), "wikilink"));
                }
            }
            for (to_id, to_title, kind) in inserted.drain() {
                insert_link
                    .execute(rusqlite::params![note.rel, to_id, to_title, kind])
                    .map_err(|e| e.to_string())?;
            }
        }
    }

    for note in parsed_notes {
        if !note.relationships.is_empty() {
            insert_note_relationships_with_resolver(&tx, &note.rel, note.relationships, |title| {
                Ok(newest_title_map
                    .get(&title.to_lowercase())
                    .map(|(_, rel)| rel.clone()))
            })?;
        }
    }

    tx.commit().map_err(|e| e.to_string())?;
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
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
            .prepare_cached("SELECT path, modified_ns, size FROM indexed_files")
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

    let note_files = collect_markdown_files_with_meta(space_root, false)?;
    let disk_paths = note_files
        .iter()
        .map(|entry| entry.rel.as_str())
        .collect::<HashSet<_>>();
    let removed = tracked
        .keys()
        .filter(|path| !disk_paths.contains(path.as_str()))
        .cloned()
        .collect::<Vec<_>>();

    let disk_count = disk_paths.len();
    drop(disk_paths);

    let changed_files = note_files
        .into_iter()
        .filter(|entry| tracked.get(&entry.rel) != Some(&entry.fingerprint))
        .collect::<Vec<_>>();

    let total = disk_count + removed.len();
    on_progress(0, total);

    if changed_files.is_empty() && removed.is_empty() {
        on_progress(total, total);
        return Ok(IndexRebuildResult { indexed: 0 });
    }

    let people_tags_enabled = people_mentions_as_tags_enabled();
    let parsed_changed = parse_files_parallel(&changed_files, people_tags_enabled)?;

    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let mut indexed = 0usize;

    for (idx, parsed) in parsed_changed.iter().enumerate() {
        let existing_etag: Option<String> = tx
            .prepare_cached("SELECT etag FROM notes WHERE id = ? LIMIT 1")
            .map_err(|e| e.to_string())?
            .query_row([&parsed.rel], |row| row.get(0))
            .ok();
        if existing_etag.as_deref() == Some(parsed.etag.as_str()) {
            let existing_ts: Option<(String, String)> = tx
                .prepare_cached("SELECT created, updated FROM notes WHERE id = ? LIMIT 1")
                .map_err(|e| e.to_string())?
                .query_row([&parsed.rel], |row| Ok((row.get(0)?, row.get(1)?)))
                .ok();
            if existing_ts.as_ref() != Some(&(parsed.created.clone(), parsed.updated.clone())) {
                tx.prepare_cached("UPDATE notes SET created = ?, updated = ? WHERE id = ?")
                    .map_err(|e| e.to_string())?
                    .execute(rusqlite::params![parsed.created, parsed.updated, parsed.rel])
                    .map_err(|e| e.to_string())?;
            }
            record_file_fingerprint_values(&tx, &parsed.rel, parsed.fingerprint)?;
        } else {
            upsert_parsed_note_in_tx(&tx, parsed)?;
        }
        indexed += 1;
        on_progress(idx + 1, total);
    }

    for (offset, note_id) in removed.iter().enumerate() {
        remove_note_in_tx(&tx, note_id)?;
        indexed += 1;
        on_progress(parsed_changed.len() + offset + 1, total);
    }

    tx.commit().map_err(|e| e.to_string())?;
    on_progress(total, total);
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
}

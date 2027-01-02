use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::Serialize;
use tauri::{Emitter, State, WebviewWindow};

use crate::space::SpaceState;

use crate::notes::archive::{ACTIVE_NOTES, ARCHIVED_NOTE_IDS, INDIVIDUALLY_ARCHIVED_NOTES};

use super::checklists::{query_note_checklist_summaries, NoteTaskSummaryItem};
use super::db::open_db;
use super::indexer::{rebuild_with_progress, sync};
use super::relationships::{query_note_relationships, NoteRelationship};
use super::search_advanced::{run_search_advanced, SearchAdvancedRequest};
use super::search_matches::expand_text_matches;
use super::tags::{
    normalize_tag, people_tag_to_handle, person_handle_to_tag, tag_depth, PEOPLE_TAG_NAMESPACE,
};
use super::types::{
    BacklinkItem, IndexProgress, IndexRebuildResult, LocalConnectionsEdge, LocalConnectionsNode,
    LocalConnectionsTagEdge, LocalConnectionsTagNode, LocalNoteConnections, NoteActivityItem,
    PersonCount, SearchResult, SpaceConnectionKind, SpaceConnections, SpaceConnectionsEdge,
    SpaceConnectionsNode, SpaceConnectionsTagEdge, SpaceConnectionsTagNode, TagCount,
};
use super::unlinked_mentions::{find_unlinked_mentions, UnlinkedMentionsResult};
use crate::index::{people_mentions_as_tags_enabled, set_people_mentions_as_tags_enabled};

#[derive(Serialize)]
pub struct AllDocsItem {
    pub note_path: String,
    pub title: String,
    pub preview: String,
    pub updated: String,
    pub created: String,
    pub tags: Vec<String>,
    pub people: Vec<String>,
    pub status: Option<String>,
}

fn tokenize_search_query(raw: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for ch in raw.chars() {
        if ch == '"' {
            in_quotes = !in_quotes;
            continue;
        }
        if ch.is_whitespace() && !in_quotes {
            if !cur.trim().is_empty() {
                out.push(cur.trim().to_string());
            }
            cur.clear();
            continue;
        }
        cur.push(ch);
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

fn escape_like(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

pub(crate) fn normalize_folder_prefix(value: Option<String>) -> Option<String> {
    value
        .map(|folder| folder.trim().trim_matches('/').replace('\\', "/"))
        .filter(|folder| !folder.is_empty())
}

pub(crate) fn parse_raw_search_query(raw_query: &str, limit: Option<u32>) -> SearchAdvancedRequest {
    let mut req = SearchAdvancedRequest {
        limit: Some(limit.unwrap_or(1500).clamp(1, 2_000)),
        ..SearchAdvancedRequest::default()
    };
    let mut tags: Vec<String> = Vec::new();
    let mut people: Vec<String> = Vec::new();
    let mut text_parts: Vec<String> = Vec::new();

    for token in tokenize_search_query(raw_query.trim()) {
        let lower = token.to_lowercase();
        if lower == "title:only" {
            req.title_only = true;
            continue;
        }
        if lower == "tag:only" {
            req.tag_only = true;
            continue;
        }
        if token.starts_with('#') {
            tags.push(token);
            continue;
        }
        if people_mentions_as_tags_enabled() && token.starts_with('@') {
            people.push(token);
            continue;
        }
        if lower.starts_with("tag:") {
            let rest = token[4..].trim();
            if !rest.is_empty() {
                tags.push(if rest.starts_with('#') {
                    rest.to_string()
                } else {
                    format!("#{rest}")
                });
            }
            continue;
        }
        if people_mentions_as_tags_enabled() && lower.starts_with("person:") {
            let rest = token[7..].trim();
            if !rest.is_empty() {
                people.push(if rest.starts_with('@') {
                    rest.to_string()
                } else {
                    format!("@{rest}")
                });
            }
            continue;
        }
        text_parts.push(token);
    }

    req.tags = tags;
    req.people = people;
    let text = text_parts.join(" ").trim().to_string();
    req.query = if text.is_empty() { None } else { Some(text) };
    req
}

#[tauri::command]
pub async fn index_rebuild(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
) -> Result<IndexRebuildResult, String> {
    let root = state.root_for_window(&window)?;
    let progress_window = window.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        rebuild_with_progress(&root, |completed, total| {
            if completed == 0 || completed == total || completed % 50 == 0 {
                let _ = progress_window.emit("index:progress", IndexProgress { completed, total });
            }
        })
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(res)
}

#[tauri::command]
pub async fn index_sync(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
) -> Result<IndexRebuildResult, String> {
    let root = state.root_for_window(&window)?;
    let progress_window = window.clone();
    tauri::async_runtime::spawn_blocking(move || {
        sync(&root, |completed, total| {
            if completed == 0 || completed == total || completed % 50 == 0 {
                let _ = progress_window.emit("index:progress", IndexProgress { completed, total });
            }
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Run a search, then expand each hit into one row per literal occurrence so the
/// palette lists match sites rather than notes. Title- and tag-scoped searches
/// are about notes, not body text, so they are left unexpanded.
fn run_search_with_matches(
    conn: &rusqlite::Connection,
    space_root: &Path,
    request: SearchAdvancedRequest,
) -> Result<Vec<SearchResult>, String> {
    let limit = request.limit.unwrap_or(200).clamp(1, 2_000) as usize;
    let expand = !request.title_only && !request.tag_only;
    let query_text = request.query.clone().unwrap_or_default();
    let notes = run_search_advanced(conn, request)?;
    if expand {
        Ok(expand_text_matches(
            space_root,
            notes,
            query_text.trim(),
            limit,
        ))
    } else {
        Ok(notes)
    }
}

#[tauri::command]
pub async fn search_advanced(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    request: SearchAdvancedRequest,
) -> Result<Vec<SearchResult>, String> {
    let root = state.root_for_window(&window)?;
    tauri::async_runtime::spawn_blocking(move || -> Result<Vec<SearchResult>, String> {
        let conn = open_db(&root)?;
        run_search_with_matches(&conn, &root, request)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn search_parse_and_run(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    raw_query: String,
    limit: Option<u32>,
    include_archived: Option<bool>,
) -> Result<Vec<SearchResult>, String> {
    let root = state.root_for_window(&window)?;
    tauri::async_runtime::spawn_blocking(move || -> Result<Vec<SearchResult>, String> {
        let mut req = parse_raw_search_query(&raw_query, limit);
        req.include_archived = include_archived.unwrap_or(false);
        let conn = open_db(&root)?;
        run_search_with_matches(&conn, &root, req)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn index_set_people_mentions_as_tags_enabled(enabled: bool) -> Result<(), String> {
    set_people_mentions_as_tags_enabled(enabled);
    Ok(())
}

fn normalize_note_paths(paths: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    paths
        .into_iter()
        .map(|path| path.trim().trim_matches('/').replace('\\', "/"))
        .filter(|path| !path.is_empty())
        .filter(|path| seen.insert(path.clone()))
        .collect()
}

struct NoteScope {
    archived: bool,
    folder_prefix: Option<String>,
    excluded_folder_prefix: Option<String>,
    tag: Option<String>,
    person_tag: Option<String>,
    query: Option<String>,
    paths: Option<Vec<String>>,
}

impl NoteScope {
    fn new(
        archived: Option<bool>,
        folder_prefix: Option<String>,
        excluded_folder_prefix: Option<String>,
        tag: Option<String>,
        person: Option<String>,
    ) -> Self {
        Self {
            archived: archived.unwrap_or(false),
            folder_prefix: normalize_folder_prefix(folder_prefix),
            excluded_folder_prefix: normalize_folder_prefix(excluded_folder_prefix),
            tag: tag.as_deref().and_then(normalize_tag),
            person_tag: person.as_deref().and_then(person_handle_to_tag),
            query: None,
            paths: None,
        }
    }

    fn matching(mut self, query: Option<String>) -> Self {
        self.query = query
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        self
    }

    fn limited_to(mut self, paths: Option<Vec<String>>) -> Self {
        self.paths = paths.map(normalize_note_paths);
        self
    }

    fn push_filters(
        &self,
        filters: &mut Vec<&'static str>,
        params: &mut Vec<rusqlite::types::Value>,
    ) {
        filters.push(if self.archived {
            INDIVIDUALLY_ARCHIVED_NOTES
        } else {
            ACTIVE_NOTES
        });
        if let Some(prefix) = self.folder_prefix.as_ref() {
            filters.push("n.path LIKE ? ESCAPE '\\'");
            params.push(rusqlite::types::Value::from(format!(
                "{}/%",
                escape_like(prefix)
            )));
        }
        if let Some(prefix) = self.excluded_folder_prefix.as_ref() {
            filters.push("n.path NOT LIKE ? ESCAPE '\\'");
            params.push(rusqlite::types::Value::from(format!(
                "{}/%",
                escape_like(prefix)
            )));
        }
        if let Some(tag) = self.tag.as_ref() {
            filters.push(
                "EXISTS (SELECT 1 FROM tags filtered_tag WHERE filtered_tag.note_id = n.id AND filtered_tag.tag NOT LIKE 'people/%' AND filtered_tag.tag = ? COLLATE NOCASE)",
            );
            params.push(rusqlite::types::Value::from(tag.clone()));
        }
        if let Some(person_tag) = self.person_tag.as_ref() {
            filters.push(
                "EXISTS (SELECT 1 FROM tags filtered_person WHERE filtered_person.note_id = n.id AND filtered_person.tag = ? COLLATE NOCASE)",
            );
            params.push(rusqlite::types::Value::from(person_tag.clone()));
        }
        if let Some(query) = self.query.as_ref() {
            filters.push(
                "(n.path LIKE ? ESCAPE '\\' OR n.title LIKE ? ESCAPE '\\' OR n.preview LIKE ? ESCAPE '\\' OR EXISTS (SELECT 1 FROM tags filtered_search WHERE filtered_search.note_id = n.id AND filtered_search.tag LIKE ? ESCAPE '\\'))",
            );
            let contains = format!("%{}%", escape_like(query));
            params.push(rusqlite::types::Value::from(contains.clone()));
            params.push(rusqlite::types::Value::from(contains.clone()));
            params.push(rusqlite::types::Value::from(contains.clone()));
            params.push(rusqlite::types::Value::from(contains));
        }
        if let Some(paths) = self.paths.as_ref() {
            filters.push("n.path IN (SELECT value FROM json_each(?))");
            params.push(rusqlite::types::Value::from(
                serde_json::Value::from(paths.as_slice()).to_string(),
            ));
        }
    }
}

#[tauri::command(rename_all = "snake_case")]
pub async fn all_docs_list(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    limit: Option<u32>,
    offset: Option<u32>,
    folder_prefix: Option<String>,
    tag: Option<String>,
    person: Option<String>,
    sort_mode: Option<String>,
    query: Option<String>,
    pinned_paths: Option<Vec<String>>,
    paths: Option<Vec<String>>,
    archived: Option<bool>,
) -> Result<Vec<AllDocsItem>, String> {
    let root = state.root_for_window(&window)?;
    let limit = limit.unwrap_or(2_000).clamp(1, 5_000) as i64;
    let offset = offset.unwrap_or(0) as i64;
    let scope = NoteScope::new(archived, folder_prefix, None, tag, person)
        .matching(query)
        .limited_to(paths);
    let pinned_paths = normalize_note_paths(pinned_paths.unwrap_or_default());
    let pinned_paths_len = pinned_paths.len();
    let pinned_paths_json =
        serde_json::to_string(&pinned_paths).map_err(|error| error.to_string())?;
    let order_template = match sort_mode.as_deref() {
        Some("name-desc") => "COALESCE(NULLIF(TRIM($table.title), ''), $table.path) COLLATE NOCASE DESC, $table.path COLLATE NOCASE DESC, $table.id DESC",
        Some("modified-asc") => "CASE WHEN $table.updated IS NULL OR $table.updated = '' THEN 1 ELSE 0 END, $table.updated ASC, COALESCE(NULLIF(TRIM($table.title), ''), $table.path) COLLATE NOCASE ASC, $table.path COLLATE NOCASE ASC, $table.id ASC",
        Some("modified-desc") => "CASE WHEN $table.updated IS NULL OR $table.updated = '' THEN 1 ELSE 0 END, $table.updated DESC, COALESCE(NULLIF(TRIM($table.title), ''), $table.path) COLLATE NOCASE ASC, $table.path COLLATE NOCASE ASC, $table.id ASC",
        Some("created-desc") => "CASE WHEN $table.created IS NULL OR $table.created = '' THEN 1 ELSE 0 END, $table.created DESC, COALESCE(NULLIF(TRIM($table.title), ''), $table.path) COLLATE NOCASE ASC, $table.path COLLATE NOCASE ASC, $table.id ASC",
        Some("created-asc") => "CASE WHEN $table.created IS NULL OR $table.created = '' THEN 1 ELSE 0 END, $table.created ASC, COALESCE(NULLIF(TRIM($table.title), ''), $table.path) COLLATE NOCASE ASC, $table.path COLLATE NOCASE ASC, $table.id ASC",
        Some("name-asc") => "COALESCE(NULLIF(TRIM($table.title), ''), $table.path) COLLATE NOCASE ASC, $table.path COLLATE NOCASE ASC, $table.id ASC",
        _ => "$table.updated DESC, $table.id DESC",
    };
    let notes_order = order_template.replace("$table", "n");
    let visible_order = order_template.replace("$table", "vn");
    tauri::async_runtime::spawn_blocking(move || -> Result<Vec<AllDocsItem>, String> {
        let conn = open_db(&root)?;
        let mut params = vec![rusqlite::types::Value::from(pinned_paths_json)];
        let mut sql = String::from(
            "WITH pinned_paths(path, pin_rank) AS (
                 SELECT CAST(value AS TEXT), CAST(key AS INTEGER)
                 FROM json_each(?)
             ),
             visible_notes AS (
                 SELECT n.id, n.path, n.title, n.preview, n.updated, n.created,
                        pinned.pin_rank
                 FROM notes n
                 LEFT JOIN pinned_paths pinned ON pinned.path = n.path ",
        );
        let mut filters = Vec::new();
        scope.push_filters(&mut filters, &mut params);
        sql.push_str("WHERE ");
        sql.push_str(&filters.join(" AND "));
        sql.push(' ');
        sql.push_str("ORDER BY ");
        // The pin rank is constant when nothing is pinned, and leaving it out lets
        // SQLite walk an index and stop at the page limit instead of sorting every note.
        if pinned_paths_len > 0 {
            sql.push_str(&format!("COALESCE(pinned.pin_rank, {}), ", pinned_paths_len));
        }
        sql.push_str(&notes_order);
        sql.push_str(
            " LIMIT ? OFFSET ?
             ),
             tag_blob AS (
                 SELECT ordered_tags.note_id, GROUP_CONCAT(ordered_tags.tag, '\n') AS tags
                 FROM (
                     SELECT t.note_id, t.tag, t.is_explicit
                     FROM tags t
                     JOIN visible_notes vn ON vn.id = t.note_id
                     WHERE t.tag NOT LIKE 'people/%'
                     ORDER BY t.note_id, t.is_explicit DESC, t.tag COLLATE NOCASE ASC
                 ) ordered_tags
                 GROUP BY ordered_tags.note_id
             ),
             people_blob AS (
                 SELECT ordered_people.note_id, GROUP_CONCAT(ordered_people.tag, '\n') AS people
                 FROM (
                     SELECT t.note_id, t.tag
                     FROM tags t
                     JOIN visible_notes vn ON vn.id = t.note_id
                     WHERE t.tag LIKE 'people/%'
                     ORDER BY t.note_id, t.tag COLLATE NOCASE ASC
                 ) ordered_people
                 GROUP BY ordered_people.note_id
             )
             SELECT vn.path, vn.title, vn.preview, vn.updated, vn.created,
                    COALESCE(tag_blob.tags, ''), COALESCE(people_blob.people, ''),
                    (
                        SELECT NULLIF(TRIM(status_property.value_text), '')
                        FROM note_properties status_property
                        WHERE status_property.note_id = vn.id
                          AND status_property.value_type = 'status'
                          AND (
                              LOWER(status_property.key) = 'status'
                              OR TRIM(status_property.value_text) <> ''
                          )
                        ORDER BY CASE
                                     WHEN status_property.key = 'status' THEN 0
                                     WHEN LOWER(status_property.key) = 'status' THEN 1
                                     ELSE 2
                                 END,
                                 status_property.ordinal
                        LIMIT 1
                    )
             FROM visible_notes vn
             LEFT JOIN tag_blob ON tag_blob.note_id = vn.id
             LEFT JOIN people_blob ON people_blob.note_id = vn.id
             ORDER BY ",
        );
        if pinned_paths_len > 0 {
            sql.push_str(&format!("COALESCE(vn.pin_rank, {}), ", pinned_paths_len));
        }
        sql.push_str(&visible_order);
        params.push(rusqlite::types::Value::from(limit));
        params.push(rusqlite::types::Value::from(offset));
        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let mut rows = stmt
            .query(rusqlite::params_from_iter(params.iter()))
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        while let Some(row) = rows.next().map_err(|e| e.to_string())? {
            let tag_blob: String = row.get(5).map_err(|e| e.to_string())?;
            let people_blob: String = row.get(6).map_err(|e| e.to_string())?;
            out.push(AllDocsItem {
                note_path: row.get(0).map_err(|e| e.to_string())?,
                title: row.get(1).map_err(|e| e.to_string())?,
                preview: row.get(2).map_err(|e| e.to_string())?,
                updated: row.get(3).map_err(|e| e.to_string())?,
                created: row.get(4).map_err(|e| e.to_string())?,
                tags: tag_blob
                    .split('\n')
                    .map(str::trim)
                    .filter(|tag| !tag.is_empty())
                    .map(ToOwned::to_owned)
                    .collect(),
                people: people_blob
                    .split('\n')
                    .filter_map(people_tag_to_handle)
                    .collect(),
                status: row.get(7).map_err(|e| e.to_string())?,
            });
        }
        Ok(out)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn all_docs_activity(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    tag: Option<String>,
    person: Option<String>,
    excluded_folder_prefix: Option<String>,
) -> Result<Vec<NoteActivityItem>, String> {
    let root = state.root_for_window(&window)?;
    let scope = NoteScope::new(None, None, excluded_folder_prefix, tag, person);
    tauri::async_runtime::spawn_blocking(move || -> Result<Vec<NoteActivityItem>, String> {
        let conn = open_db(&root)?;
        let mut filters = Vec::new();
        let mut params = Vec::new();
        scope.push_filters(&mut filters, &mut params);
        let sql = format!(
            "SELECT n.path, n.created, n.updated FROM notes n WHERE {} ORDER BY n.updated DESC, n.id DESC",
            filters.join(" AND ")
        );
        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(rusqlite::params_from_iter(params.iter()), |row| {
                Ok(NoteActivityItem {
                    note_path: row.get(0)?,
                    created: row.get(1)?,
                    updated: row.get(2)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn all_docs_count(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    folder_prefix: Option<String>,
    excluded_folder_prefix: Option<String>,
    tag: Option<String>,
    person: Option<String>,
    archived: Option<bool>,
) -> Result<u32, String> {
    let root = state.root_for_window(&window)?;
    let scope = NoteScope::new(archived, folder_prefix, excluded_folder_prefix, tag, person);
    tauri::async_runtime::spawn_blocking(move || -> Result<u32, String> {
        let conn = open_db(&root)?;
        let mut filters = Vec::new();
        let mut params = Vec::new();
        scope.push_filters(&mut filters, &mut params);
        let sql = format!(
            "SELECT COUNT(*) FROM notes n WHERE {}",
            filters.join(" AND ")
        );
        let count: i64 = conn
            .query_row(&sql, rusqlite::params_from_iter(params.iter()), |row| {
                row.get(0)
            })
            .map_err(|e| e.to_string())?;
        Ok(count.max(0) as u32 + 100)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn tags_list(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    limit: Option<u32>,
    offset: Option<u32>,
    query: Option<String>,
) -> Result<Vec<TagCount>, String> {
    let root = state.root_for_window(&window)?;
    let limit = limit.unwrap_or(200).min(2000) as i64;
    let offset = offset.unwrap_or(0) as i64;
    let query = query
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    tauri::async_runtime::spawn_blocking(move || -> Result<Vec<TagCount>, String> {
        let conn = open_db(&root)?;
        list_tags(&conn, limit, offset, query.as_deref())
    })
    .await
    .map_err(|e| e.to_string())?
}

fn list_tags(
    conn: &rusqlite::Connection,
    limit: i64,
    offset: i64,
    query: Option<&str>,
) -> Result<Vec<TagCount>, String> {
    let mut sql = format!(
        "SELECT tag,
                SUM(CASE WHEN is_explicit = 1 THEN 1 ELSE 0 END) AS direct_count,
                COUNT(*) AS total_count,
                MAX(is_explicit) AS is_explicit
         FROM tags
         WHERE tag NOT LIKE 'people/%' AND note_id NOT IN ({ARCHIVED_NOTE_IDS})",
    );
    let mut params: Vec<rusqlite::types::Value> = Vec::new();
    let mut order_by = String::from("tag ASC");
    if let Some(query) = query {
        let escaped = escape_like(query);
        let prefix = format!("{escaped}%");
        let contains = format!("%{escaped}%");
        sql.push_str(" AND (tag LIKE ? ESCAPE '\\' OR tag LIKE ? ESCAPE '\\')");
        params.push(rusqlite::types::Value::from(prefix.clone()));
        params.push(rusqlite::types::Value::from(contains));
        sql.push_str(" GROUP BY tag HAVING MAX(is_explicit) = 1");
        order_by = String::from(
            "CASE
                WHEN tag = ? THEN 0
                WHEN tag LIKE ? ESCAPE '\\' THEN 1
                ELSE 2
             END,
             tag ASC",
        );
        params.push(rusqlite::types::Value::from(query.to_string()));
        params.push(rusqlite::types::Value::from(prefix));
    } else {
        sql.push_str(" GROUP BY tag");
    }
    sql.push_str(" ORDER BY ");
    sql.push_str(&order_by);
    sql.push_str(" LIMIT ? OFFSET ?");
    params.push(rusqlite::types::Value::from(limit));
    params.push(rusqlite::types::Value::from(offset));

    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let mut rows = stmt
        .query(rusqlite::params_from_iter(params.iter()))
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let tag = row.get::<_, String>(0).map_err(|e| e.to_string())?;
        out.push(TagCount {
            depth: tag_depth(&tag) as u32,
            direct_count: row.get::<_, i64>(1).map_err(|e| e.to_string())? as u32,
            total_count: row.get::<_, i64>(2).map_err(|e| e.to_string())? as u32,
            is_explicit: row.get::<_, i64>(3).map_err(|e| e.to_string())? > 0,
            tag,
        });
    }
    Ok(out)
}

#[tauri::command]
pub async fn people_list(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> Result<Vec<PersonCount>, String> {
    let root = state.root_for_window(&window)?;
    let limit = limit.unwrap_or(200).min(2000) as i64;
    let offset = offset.unwrap_or(0) as i64;
    tauri::async_runtime::spawn_blocking(move || -> Result<Vec<PersonCount>, String> {
        let conn = open_db(&root)?;
        list_people(&conn, limit, offset)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn list_people(
    conn: &rusqlite::Connection,
    limit: i64,
    offset: i64,
) -> Result<Vec<PersonCount>, String> {
    if !people_mentions_as_tags_enabled() {
        return Ok(Vec::new());
    }
    let mut stmt = conn
        .prepare(&format!(
            "SELECT tag, COUNT(*) AS total_count
             FROM tags
             WHERE tag LIKE ? AND is_explicit = 1
               AND note_id NOT IN ({ARCHIVED_NOTE_IDS})
             GROUP BY tag
             ORDER BY tag ASC
             LIMIT ? OFFSET ?",
        ))
        .map_err(|e| e.to_string())?;
    let mut rows = stmt
        .query(rusqlite::params![
            format!("{PEOPLE_TAG_NAMESPACE}%"),
            limit,
            offset
        ])
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let tag = row.get::<_, String>(0).map_err(|e| e.to_string())?;
        let Some(handle) = people_tag_to_handle(&tag) else {
            continue;
        };
        out.push(PersonCount {
            handle,
            count: row.get::<_, i64>(1).map_err(|e| e.to_string())? as u32,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use crate::index::schema::ensure_schema;
    use crate::index::tags::{expand_indexed_people, expand_indexed_tags};
    use crate::index::{people_mentions_as_tags_test_lock, set_people_mentions_as_tags_enabled};

    use super::{list_people, list_tags};

    #[test]
    fn list_tags_reports_direct_and_total_counts_for_virtual_parents() {
        let conn = Connection::open_in_memory().unwrap();
        ensure_schema(&conn).unwrap();

        for tag in expand_indexed_tags(&["work/today/further".to_string()]) {
            conn.execute(
                "INSERT INTO tags(note_id, tag, is_explicit) VALUES(?, ?, ?)",
                rusqlite::params![
                    "notes/leaf.md",
                    tag.tag,
                    if tag.is_explicit { 1 } else { 0 }
                ],
            )
            .unwrap();
        }
        for tag in expand_indexed_tags(&["work".to_string()]) {
            conn.execute(
                "INSERT INTO tags(note_id, tag, is_explicit) VALUES(?, ?, ?)",
                rusqlite::params![
                    "notes/root.md",
                    tag.tag,
                    if tag.is_explicit { 1 } else { 0 }
                ],
            )
            .unwrap();
        }

        let tags = list_tags(&conn, 50, 0, None).unwrap();
        assert_eq!(tags.len(), 3);

        let root = tags.iter().find(|tag| tag.tag == "work").unwrap();
        assert_eq!(root.direct_count, 1);
        assert_eq!(root.total_count, 2);
        assert!(root.is_explicit);
        assert_eq!(root.depth, 0);

        let intermediate = tags.iter().find(|tag| tag.tag == "work/today").unwrap();
        assert_eq!(intermediate.direct_count, 0);
        assert_eq!(intermediate.total_count, 1);
        assert!(!intermediate.is_explicit);
        assert_eq!(intermediate.depth, 1);
    }

    #[test]
    fn list_tags_excludes_people_namespace_and_people_list_strips_prefix() {
        let _lock = people_mentions_as_tags_test_lock();
        set_people_mentions_as_tags_enabled(true);
        let conn = Connection::open_in_memory().unwrap();
        ensure_schema(&conn).unwrap();

        for tag in expand_indexed_tags(&["work".to_string()]) {
            conn.execute(
                "INSERT INTO tags(note_id, tag, is_explicit) VALUES(?, ?, ?)",
                rusqlite::params![
                    "notes/work.md",
                    tag.tag,
                    if tag.is_explicit { 1 } else { 0 }
                ],
            )
            .unwrap();
        }
        let people_tags = expand_indexed_people(&["@alice".to_string()]);
        assert_eq!(
            people_tags
                .iter()
                .map(|tag| tag.tag.as_str())
                .collect::<Vec<_>>(),
            vec!["people/alice"]
        );
        for tag in people_tags {
            conn.execute(
                "INSERT INTO tags(note_id, tag, is_explicit) VALUES(?, ?, ?)",
                rusqlite::params![
                    "notes/person.md",
                    tag.tag,
                    if tag.is_explicit { 1 } else { 0 }
                ],
            )
            .unwrap();
        }

        let tags = list_tags(&conn, 50, 0, None).unwrap();
        assert_eq!(
            tags.iter().map(|tag| tag.tag.as_str()).collect::<Vec<_>>(),
            vec!["work"]
        );

        let people = list_people(&conn, 50, 0).unwrap();
        assert_eq!(people.len(), 1);
        assert_eq!(people[0].handle, "alice");
        assert_eq!(people[0].count, 1);
        set_people_mentions_as_tags_enabled(false);
    }
}

#[tauri::command(rename_all = "snake_case")]
pub async fn task_summaries_for_paths(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    note_paths: Vec<String>,
) -> Result<Vec<NoteTaskSummaryItem>, String> {
    let root = state.root_for_window(&window)?;
    tauri::async_runtime::spawn_blocking(move || -> Result<Vec<NoteTaskSummaryItem>, String> {
        let normalized_paths = note_paths
            .into_iter()
            .map(|path| path.trim().replace('\\', "/"))
            .filter(|path| !path.is_empty())
            .collect::<Vec<_>>();

        let conn = open_db(&root)?;
        query_note_checklist_summaries(&conn, &normalized_paths)
    })
    .await
    .map_err(|e| e.to_string())?
}

pub(crate) fn query_backlinks(
    conn: &rusqlite::Connection,
    note_id: &str,
) -> Result<Vec<BacklinkItem>, String> {
    let stem = Path::new(note_id)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();
    let mut stmt = conn
        .prepare(
            "SELECT DISTINCT n.id, n.title, n.updated
             FROM notes n
             JOIN (
                SELECT l.from_id
                FROM links l
                WHERE l.to_id = ? OR (l.to_title IS NOT NULL AND l.to_title = ?)
                UNION
                SELECT r.from_id
                FROM note_relationships r
                WHERE r.to_id = ? OR r.to_title = ? OR r.target_title = ?
             ) refs ON refs.from_id = n.id
             ORDER BY n.updated DESC
             LIMIT 100",
        )
        .map_err(|e| e.to_string())?;
    let mut rows = stmt
        .query(rusqlite::params![note_id, stem, note_id, stem, stem])
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        out.push(BacklinkItem {
            id: row.get(0).map_err(|e| e.to_string())?,
            title: row.get(1).map_err(|e| e.to_string())?,
            updated: row.get(2).map_err(|e| e.to_string())?,
        });
    }
    Ok(out)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn backlinks(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    note_id: String,
    _space_path: Option<String>,
) -> Result<Vec<BacklinkItem>, String> {
    let root = state.root_for_window(&window)?;
    tauri::async_runtime::spawn_blocking(move || -> Result<Vec<BacklinkItem>, String> {
        let conn = open_db(&root)?;
        query_backlinks(&conn, &note_id)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn unlinked_mentions(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    note_id: String,
) -> Result<UnlinkedMentionsResult, String> {
    let root = state.root_for_window(&window)?;
    tauri::async_runtime::spawn_blocking(move || -> Result<UnlinkedMentionsResult, String> {
        let conn = open_db(&root)?;
        find_unlinked_mentions(&conn, &root, &note_id)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn note_relationships(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    note_id: String,
) -> Result<Vec<NoteRelationship>, String> {
    let root = state.root_for_window(&window)?;
    tauri::async_runtime::spawn_blocking(move || -> Result<Vec<NoteRelationship>, String> {
        let conn = open_db(&root)?;
        query_note_relationships(&conn, &note_id)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn local_note_connections_for_conn(
    conn: &rusqlite::Connection,
    note_id: &str,
) -> Result<LocalNoteConnections, String> {
    const COMMON_TAG_LIMIT: usize = 12;
    const TAGGED_NOTES_PER_TAG_LIMIT: usize = 12;
    const TOTAL_TAGGED_NOTES_LIMIT: usize = 64;

    let center = conn
        .query_row(
            "SELECT id, title FROM notes WHERE id = ? LIMIT 1",
            [note_id],
            |row| {
                Ok(LocalConnectionsNode {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    is_center: true,
                })
            },
        )
        .map_err(|e| e.to_string())?;

    let mut nodes_by_id = HashMap::new();
    nodes_by_id.insert(center.id.clone(), LocalConnectionsNode { ..center.clone() });

    let mut neighbor_stmt = conn
        .prepare(&format!(
            "SELECT DISTINCT n.id, n.title
             FROM notes n
             JOIN (
                SELECT l.to_id AS note_id
                FROM links l
                WHERE l.from_id = ? AND l.to_id IS NOT NULL
                UNION
                SELECT l.from_id AS note_id
                FROM links l
                WHERE l.to_id = ?
                UNION
                SELECT r.to_id AS note_id
                FROM note_relationships r
                WHERE r.from_id = ? AND r.to_id IS NOT NULL
                UNION
                SELECT r.from_id AS note_id
                FROM note_relationships r
                WHERE r.to_id = ?
             ) related ON related.note_id = n.id
             WHERE n.id <> ? AND {ACTIVE_NOTES}",
        ))
        .map_err(|e| e.to_string())?;
    let mut neighbor_rows = neighbor_stmt
        .query(rusqlite::params![
            note_id, note_id, note_id, note_id, note_id
        ])
        .map_err(|e| e.to_string())?;
    while let Some(row) = neighbor_rows.next().map_err(|e| e.to_string())? {
        let id: String = row.get(0).map_err(|e| e.to_string())?;
        let title: String = row.get(1).map_err(|e| e.to_string())?;
        nodes_by_id.insert(
            id.clone(),
            LocalConnectionsNode {
                id,
                title,
                is_center: false,
            },
        );
    }

    let seed_node_ids = nodes_by_id.keys().cloned().collect::<Vec<_>>();
    let (tags, tagged_nodes, tag_edges) = local_connections_tag_expansion_for_seed_nodes(
        conn,
        note_id,
        &seed_node_ids,
        COMMON_TAG_LIMIT,
        TAGGED_NOTES_PER_TAG_LIMIT,
        TOTAL_TAGGED_NOTES_LIMIT,
    )?;
    for node in tagged_nodes {
        nodes_by_id.entry(node.id.clone()).or_insert(node);
    }

    let node_ids = nodes_by_id.keys().cloned().collect::<Vec<_>>();
    let placeholders = std::iter::repeat_n("?", node_ids.len())
        .collect::<Vec<_>>()
        .join(", ");
    let edge_query = format!(
        "SELECT DISTINCT from_id, to_id
         FROM (
            SELECT from_id, to_id
            FROM links
            WHERE to_id IS NOT NULL
            UNION
            SELECT from_id, to_id
            FROM note_relationships
            WHERE to_id IS NOT NULL
         )
         WHERE from_id IN ({placeholders})
           AND to_id IN ({placeholders})
           AND from_id <> to_id"
    );
    let mut edge_stmt = conn.prepare(&edge_query).map_err(|e| e.to_string())?;
    let params = rusqlite::params_from_iter(node_ids.iter().chain(node_ids.iter()));
    let mut edge_rows = edge_stmt.query(params).map_err(|e| e.to_string())?;
    let mut edges = Vec::new();
    while let Some(row) = edge_rows.next().map_err(|e| e.to_string())? {
        edges.push(LocalConnectionsEdge {
            source: row.get(0).map_err(|e| e.to_string())?,
            target: row.get(1).map_err(|e| e.to_string())?,
        });
    }

    let mut nodes = nodes_by_id.into_values().collect::<Vec<_>>();
    nodes.sort_by(|left, right| {
        right
            .is_center
            .cmp(&left.is_center)
            .then_with(|| left.title.to_lowercase().cmp(&right.title.to_lowercase()))
            .then_with(|| left.id.cmp(&right.id))
    });

    Ok(LocalNoteConnections {
        center,
        nodes,
        edges,
        tags,
        tag_edges,
    })
}

fn local_connections_tag_id(tag: &str) -> String {
    format!("glyph:tag:{tag}")
}

fn local_connections_tag_expansion_for_seed_nodes(
    conn: &rusqlite::Connection,
    center_id: &str,
    seed_node_ids: &[String],
    tag_limit: usize,
    notes_per_tag_limit: usize,
    total_tagged_notes_limit: usize,
) -> Result<
    (
        Vec<LocalConnectionsTagNode>,
        Vec<LocalConnectionsNode>,
        Vec<LocalConnectionsTagEdge>,
    ),
    String,
> {
    if seed_node_ids.len() < 2 {
        return Ok((Vec::new(), Vec::new(), Vec::new()));
    }

    let seed_placeholders = std::iter::repeat_n("?", seed_node_ids.len())
        .collect::<Vec<_>>()
        .join(", ");
    let tag_query = format!(
        "SELECT tag
         FROM tags
         WHERE is_explicit = 1
           AND tag NOT LIKE ?
           AND note_id IN ({seed_placeholders})
         GROUP BY tag
         HAVING COUNT(*) > 1
         ORDER BY COUNT(*) DESC, tag COLLATE NOCASE ASC
         LIMIT ?"
    );
    let mut params = Vec::<rusqlite::types::Value>::new();
    params.push(format!("{PEOPLE_TAG_NAMESPACE}%").into());
    params.extend(seed_node_ids.iter().cloned().map(Into::into));
    params.push((tag_limit as i64).into());

    let mut tag_stmt = conn.prepare(&tag_query).map_err(|e| e.to_string())?;
    let mut tag_rows = tag_stmt
        .query(rusqlite::params_from_iter(params))
        .map_err(|e| e.to_string())?;
    let mut tag_names = Vec::new();
    while let Some(row) = tag_rows.next().map_err(|e| e.to_string())? {
        tag_names.push(row.get::<_, String>(0).map_err(|e| e.to_string())?);
    }

    if tag_names.is_empty() {
        return Ok((Vec::new(), Vec::new(), Vec::new()));
    }

    let edge_query = format!(
        "SELECT n.id, n.title
         FROM tags t
         JOIN notes n ON n.id = t.note_id
         WHERE t.is_explicit = 1 AND ({ACTIVE_NOTES} OR n.id = ?)
           AND t.tag = ?
         ORDER BY CASE WHEN n.id IN ({seed_placeholders}) THEN 0 ELSE 1 END,
                  n.title COLLATE NOCASE ASC,
                  n.id ASC
         LIMIT ?"
    );
    let mut tag_edges = Vec::new();
    let mut tagged_nodes_by_id = HashMap::<String, LocalConnectionsNode>::new();
    let mut note_count_by_tag = HashMap::<String, u32>::new();
    let mut edge_stmt = conn.prepare(&edge_query).map_err(|e| e.to_string())?;
    for tag in &tag_names {
        if tagged_nodes_by_id.len() >= total_tagged_notes_limit {
            break;
        }

        let mut edge_params = Vec::<rusqlite::types::Value>::new();
        edge_params.push(center_id.to_string().into());
        edge_params.push(tag.clone().into());
        edge_params.extend(seed_node_ids.iter().cloned().map(Into::into));
        edge_params.push((notes_per_tag_limit as i64).into());
        let mut edge_rows = edge_stmt
            .query(rusqlite::params_from_iter(edge_params))
            .map_err(|e| e.to_string())?;
        while let Some(row) = edge_rows.next().map_err(|e| e.to_string())? {
            if tagged_nodes_by_id.len() >= total_tagged_notes_limit {
                break;
            }

            let tag_note_count = note_count_by_tag.get(tag).copied().unwrap_or(0) as usize;
            if tag_note_count >= notes_per_tag_limit {
                break;
            }

            let note_id: String = row.get(0).map_err(|e| e.to_string())?;
            let title: String = row.get(1).map_err(|e| e.to_string())?;
            tagged_nodes_by_id
                .entry(note_id.clone())
                .or_insert(LocalConnectionsNode {
                    id: note_id.clone(),
                    title,
                    is_center: false,
                });
            *note_count_by_tag.entry(tag.clone()).or_insert(0) += 1;
            tag_edges.push(LocalConnectionsTagEdge {
                tag_id: local_connections_tag_id(tag),
                note_id,
            });
        }
    }

    let tags = tag_names
        .into_iter()
        .filter(|tag| note_count_by_tag.contains_key(tag))
        .map(|tag| LocalConnectionsTagNode {
            id: local_connections_tag_id(&tag),
            title: format!("#{tag}"),
        })
        .collect::<Vec<_>>();

    Ok((
        tags,
        tagged_nodes_by_id.into_values().collect::<Vec<_>>(),
        tag_edges,
    ))
}

fn space_connections_for_conn(conn: &rusqlite::Connection) -> Result<SpaceConnections, String> {
    let people_tag_like = format!("{PEOPLE_TAG_NAMESPACE}%");
    let node_query = format!(
        "SELECT n.id, n.title
         FROM notes n
         WHERE {ACTIVE_NOTES}
         ORDER BY n.title COLLATE NOCASE ASC, n.id ASC"
    );
    let mut node_stmt = conn.prepare(&node_query).map_err(|e| e.to_string())?;
    let mut node_rows = node_stmt.query([]).map_err(|e| e.to_string())?;
    let mut nodes = Vec::new();
    while let Some(row) = node_rows.next().map_err(|e| e.to_string())? {
        nodes.push(SpaceConnectionsNode {
            id: row.get(0).map_err(|e| e.to_string())?,
            title: row.get(1).map_err(|e| e.to_string())?,
        });
    }

    if nodes.is_empty() {
        return Ok(SpaceConnections {
            nodes: Vec::new(),
            edges: Vec::new(),
            tags: Vec::new(),
            tag_edges: Vec::new(),
        });
    }

    let edge_query = format!(
        "SELECT from_id, to_id, kind, SUM(weight) AS weight
         FROM (
            SELECT l.from_id, l.to_id, 'link' AS kind, COUNT(*) AS weight
            FROM links l
            JOIN notes source ON source.id = l.from_id
            JOIN notes target ON target.id = l.to_id
            WHERE l.to_id IS NOT NULL AND l.from_id <> l.to_id
              AND source.id NOT IN ({archived}) AND target.id NOT IN ({archived})
            GROUP BY l.from_id, l.to_id
            UNION ALL
            SELECT r.from_id, r.to_id, 'relationship' AS kind, COUNT(*) AS weight
            FROM note_relationships r
            JOIN notes source ON source.id = r.from_id
            JOIN notes target ON target.id = r.to_id
            WHERE r.to_id IS NOT NULL AND r.from_id <> r.to_id
              AND source.id NOT IN ({archived}) AND target.id NOT IN ({archived})
            GROUP BY r.from_id, r.to_id
         )
         GROUP BY from_id, to_id, kind
         ORDER BY from_id COLLATE NOCASE ASC, to_id COLLATE NOCASE ASC, kind ASC",
        archived = ARCHIVED_NOTE_IDS
    );
    let mut edge_stmt = conn.prepare(&edge_query).map_err(|e| e.to_string())?;
    let mut edge_rows = edge_stmt.query([]).map_err(|e| e.to_string())?;
    let mut edges = Vec::new();
    while let Some(row) = edge_rows.next().map_err(|e| e.to_string())? {
        let from_id: String = row.get(0).map_err(|e| e.to_string())?;
        let to_id: String = row.get(1).map_err(|e| e.to_string())?;
        let kind = match row.get::<_, String>(2).map_err(|e| e.to_string())?.as_str() {
            "link" => SpaceConnectionKind::Link,
            "relationship" => SpaceConnectionKind::Relationship,
            other => return Err(format!("unsupported connection kind '{other}'")),
        };
        edges.push(SpaceConnectionsEdge {
            from_id,
            to_id,
            kind,
            weight: row.get::<_, i64>(3).map_err(|e| e.to_string())?.max(1) as u32,
        });
    }

    let tag_query = format!(
        "SELECT t.tag, COUNT(DISTINCT t.note_id) AS note_count
         FROM tags t
         JOIN notes n ON n.id = t.note_id
         WHERE t.is_explicit = 1 AND {ACTIVE_NOTES}
           AND t.tag NOT LIKE ?1
         GROUP BY t.tag
         ORDER BY t.tag COLLATE NOCASE ASC"
    );
    let mut tag_stmt = conn.prepare(&tag_query).map_err(|e| e.to_string())?;
    let mut tag_rows = tag_stmt
        .query([&people_tag_like])
        .map_err(|e| e.to_string())?;
    let mut tags = Vec::new();
    while let Some(row) = tag_rows.next().map_err(|e| e.to_string())? {
        let tag: String = row.get(0).map_err(|e| e.to_string())?;
        tags.push(SpaceConnectionsTagNode {
            id: local_connections_tag_id(&tag),
            title: format!("#{tag}"),
            note_count: row.get::<_, i64>(1).map_err(|e| e.to_string())? as u32,
        });
    }

    let tag_edge_query = format!(
        "SELECT t.note_id, t.tag
         FROM tags t
         JOIN notes n ON n.id = t.note_id
         WHERE t.is_explicit = 1 AND {ACTIVE_NOTES}
           AND t.tag NOT LIKE ?1
         ORDER BY t.tag COLLATE NOCASE ASC, t.note_id COLLATE NOCASE ASC"
    );
    let mut tag_edge_stmt = conn.prepare(&tag_edge_query).map_err(|e| e.to_string())?;
    let mut tag_edge_rows = tag_edge_stmt
        .query([&people_tag_like])
        .map_err(|e| e.to_string())?;
    let mut tag_edges = Vec::new();
    while let Some(row) = tag_edge_rows.next().map_err(|e| e.to_string())? {
        let note_id: String = row.get(0).map_err(|e| e.to_string())?;
        let tag: String = row.get(1).map_err(|e| e.to_string())?;
        tag_edges.push(SpaceConnectionsTagEdge {
            tag_id: local_connections_tag_id(&tag),
            note_id,
        });
    }

    Ok(SpaceConnections {
        nodes,
        edges,
        tags,
        tag_edges,
    })
}

#[tauri::command(rename_all = "snake_case")]
pub async fn note_local_connections(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    note_id: String,
) -> Result<LocalNoteConnections, String> {
    let root = state.root_for_window(&window)?;
    tauri::async_runtime::spawn_blocking(move || -> Result<LocalNoteConnections, String> {
        let conn = open_db(&root)?;
        local_note_connections_for_conn(&conn, &note_id)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn space_connections(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
) -> Result<SpaceConnections, String> {
    let root = state.root_for_window(&window)?;
    tauri::async_runtime::spawn_blocking(move || -> Result<SpaceConnections, String> {
        let conn = open_db(&root)?;
        space_connections_for_conn(&conn)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod local_connections_tests {
    use rusqlite::Connection;

    use crate::index::schema::ensure_schema;

    use super::{local_connections_tag_expansion_for_seed_nodes, local_note_connections_for_conn};

    #[test]
    fn local_note_connections_returns_center_neighbors_and_internal_edges() {
        let conn = Connection::open_in_memory().unwrap();
        ensure_schema(&conn).unwrap();

        for (id, title) in [
            ("notes/center.md", "Center"),
            ("notes/outgoing.md", "Outgoing"),
            ("notes/incoming.md", "Incoming"),
            ("notes/mutual.md", "Mutual"),
            ("notes/neighbor-link.md", "Neighbor Link"),
        ] {
            conn.execute(
                "INSERT INTO notes(id, title, created, updated, path, etag, preview)
                 VALUES(?, ?, '2026-01-01', '2026-01-01', ?, ?, '')",
                rusqlite::params![id, title, id, format!("{id}-etag")],
            )
            .unwrap();
        }

        for (from_id, to_id) in [
            ("notes/center.md", "notes/outgoing.md"),
            ("notes/incoming.md", "notes/center.md"),
            ("notes/center.md", "notes/mutual.md"),
            ("notes/mutual.md", "notes/center.md"),
            ("notes/outgoing.md", "notes/neighbor-link.md"),
        ] {
            conn.execute(
                "INSERT INTO links(from_id, to_id, to_title, kind) VALUES(?, ?, NULL, 'note')",
                rusqlite::params![from_id, to_id],
            )
            .unwrap();
        }

        conn.execute(
            "INSERT INTO links(from_id, to_id, to_title, kind) VALUES(?, NULL, ?, 'wikilink')",
            rusqlite::params!["notes/center.md", "Missing Note"],
        )
        .unwrap();

        let graph = local_note_connections_for_conn(&conn, "notes/center.md").unwrap();
        assert_eq!(graph.center.id, "notes/center.md");
        assert_eq!(graph.nodes.len(), 4);

        let node_ids = graph
            .nodes
            .iter()
            .map(|node| node.id.as_str())
            .collect::<Vec<_>>();
        assert!(node_ids.contains(&"notes/center.md"));
        assert!(node_ids.contains(&"notes/outgoing.md"));
        assert!(node_ids.contains(&"notes/incoming.md"));
        assert!(node_ids.contains(&"notes/mutual.md"));
        assert!(!node_ids.contains(&"notes/neighbor-link.md"));

        let edges = graph
            .edges
            .iter()
            .map(|edge| (edge.source.as_str(), edge.target.as_str()))
            .collect::<Vec<_>>();
        assert!(edges.contains(&("notes/center.md", "notes/outgoing.md")));
        assert!(edges.contains(&("notes/incoming.md", "notes/center.md")));
        assert!(edges.contains(&("notes/center.md", "notes/mutual.md")));
        assert!(edges.contains(&("notes/mutual.md", "notes/center.md")));
        assert!(!edges.contains(&("notes/outgoing.md", "notes/neighbor-link.md")));

        for id in ["notes/center.md", "notes/outgoing.md", "notes/mutual.md"] {
            conn.execute(
                "INSERT INTO tags(note_id, tag, is_explicit) VALUES(?, 'shared', 1)",
                [id],
            )
            .unwrap();
        }
        for id in ["notes/center.md", "notes/mutual.md"] {
            conn.execute("INSERT INTO note_properties(note_id, key, value_type, value_text, value_json) VALUES(?, 'archived', 'checkbox', 'true', 'true')", [id]).unwrap();
        }
        let graph = local_note_connections_for_conn(&conn, "notes/center.md").unwrap();
        assert!(graph
            .tag_edges
            .iter()
            .any(|edge| edge.note_id == "notes/center.md"));
        assert!(graph
            .tag_edges
            .iter()
            .any(|edge| edge.note_id == "notes/outgoing.md"));
        assert!(!graph
            .tag_edges
            .iter()
            .any(|edge| edge.note_id == "notes/mutual.md"));
        assert!(!graph.nodes.iter().any(|node| node.id == "notes/mutual.md"));
    }

    #[test]
    fn local_note_connections_handles_single_isolated_note() {
        let conn = Connection::open_in_memory().unwrap();
        ensure_schema(&conn).unwrap();

        conn.execute(
            "INSERT INTO notes(id, title, created, updated, path, etag, preview)
             VALUES('notes/solo.md', 'Solo', '2026-01-01', '2026-01-01', 'notes/solo.md', 'solo-etag', '')",
            [],
        )
        .unwrap();

        let graph = local_note_connections_for_conn(&conn, "notes/solo.md").unwrap();
        assert_eq!(graph.center.id, "notes/solo.md");
        assert_eq!(graph.nodes.len(), 1);
        assert!(graph.nodes[0].is_center);
        assert!(graph.edges.is_empty());
    }

    #[test]
    fn local_note_connections_caps_tag_expansion_per_tag() {
        let conn = Connection::open_in_memory().unwrap();
        ensure_schema(&conn).unwrap();

        for (id, title) in [
            ("notes/center.md".to_string(), "Center".to_string()),
            ("notes/neighbor.md".to_string(), "Neighbor".to_string()),
        ]
        .into_iter()
        .chain((0..20).map(|index| {
            (
                format!("notes/common-{index:02}.md"),
                format!("Common {index:02}"),
            )
        })) {
            conn.execute(
                "INSERT INTO notes(id, title, created, updated, path, etag, preview)
                 VALUES(?, ?, '2026-01-01', '2026-01-01', ?, ?, '')",
                rusqlite::params![&id, &title, &id, format!("{id}-etag")],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO tags(note_id, tag, is_explicit) VALUES(?, 'project', 1)",
                [&id],
            )
            .unwrap();
        }

        conn.execute(
            "INSERT INTO links(from_id, to_id, to_title, kind) VALUES(?, ?, NULL, 'note')",
            rusqlite::params!["notes/center.md", "notes/neighbor.md"],
        )
        .unwrap();

        let graph = local_note_connections_for_conn(&conn, "notes/center.md").unwrap();
        assert_eq!(graph.nodes.len(), 12);
        assert_eq!(graph.tag_edges.len(), 12);
        assert!(graph.nodes.iter().any(|node| node.id == "notes/center.md"));
        assert!(graph
            .nodes
            .iter()
            .any(|node| node.id == "notes/neighbor.md"));
        assert!(!graph
            .nodes
            .iter()
            .any(|node| node.id == "notes/common-10.md"));
        assert_eq!(graph.tags.len(), 1);
        assert_eq!(graph.tags[0].title, "#project");
    }

    #[test]
    fn local_connections_tag_expansion_caps_total_expanded_nodes() {
        let conn = Connection::open_in_memory().unwrap();
        ensure_schema(&conn).unwrap();

        for (id, title) in [
            ("notes/center.md".to_string(), "Center".to_string()),
            ("notes/neighbor.md".to_string(), "Neighbor".to_string()),
        ]
        .into_iter()
        .chain((0..20).map(|index| {
            (
                format!("notes/tagged-{index:02}.md"),
                format!("Tagged {index:02}"),
            )
        })) {
            conn.execute(
                "INSERT INTO notes(id, title, created, updated, path, etag, preview)
                 VALUES(?, ?, '2026-01-01', '2026-01-01', ?, ?, '')",
                rusqlite::params![&id, &title, &id, format!("{id}-etag")],
            )
            .unwrap();
            for tag in ["project", "todo"] {
                conn.execute(
                    "INSERT INTO tags(note_id, tag, is_explicit) VALUES(?, ?, 1)",
                    rusqlite::params![&id, tag],
                )
                .unwrap();
            }
        }

        let seed_node_ids = vec![
            "notes/center.md".to_string(),
            "notes/neighbor.md".to_string(),
        ];
        let (tags, tagged_nodes, tag_edges) = local_connections_tag_expansion_for_seed_nodes(
            &conn,
            &seed_node_ids[0],
            &seed_node_ids,
            12,
            12,
            5,
        )
        .unwrap();

        assert_eq!(tagged_nodes.len(), 5);
        assert_eq!(tag_edges.len(), 5);
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].title, "#project");
    }
}

#[cfg(test)]
mod space_connections_tests {
    use rusqlite::Connection;

    use crate::index::schema::ensure_schema;
    use crate::index::tags::PEOPLE_TAG_NAMESPACE;

    use super::space_connections_for_conn;
    use crate::index::types::SpaceConnectionKind;
    use crate::notes::archive::{ACTIVE_NOTES, INDIVIDUALLY_ARCHIVED_NOTES};

    fn insert_note(conn: &Connection, id: &str, title: &str) {
        conn.execute(
            "INSERT INTO notes(id, title, created, updated, path, etag, preview)
             VALUES(?, ?, '2026-01-01', '2026-01-01', ?, ?, '')",
            rusqlite::params![id, title, id, format!("{id}-etag")],
        )
        .unwrap();
    }

    #[test]
    fn archived_folders_hide_only_their_own_notes() {
        let conn = Connection::open_in_memory().unwrap();
        ensure_schema(&conn).unwrap();
        for id in [
            "agents/plan.md",
            "agents/sub/both.md",
            "agents-old/keep.md",
            "agents.md",
            "solo.md",
        ] {
            insert_note(&conn, id, id);
        }
        for id in ["agents/sub/both.md", "solo.md"] {
            conn.execute("INSERT INTO note_properties(note_id, key, value_type, value_text, value_json) VALUES(?, 'archived', 'checkbox', 'true', 'true')", [id]).unwrap();
        }
        conn.execute("INSERT INTO archived_folders(path) VALUES('agents')", [])
            .unwrap();

        let matching = |filter: &str| {
            conn.prepare(&format!(
                "SELECT n.id FROM notes n WHERE {filter} ORDER BY n.id"
            ))
            .unwrap()
            .query_map([], |row| row.get::<_, String>(0))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
        };
        assert_eq!(matching(ACTIVE_NOTES), ["agents-old/keep.md", "agents.md"]);
        assert_eq!(matching(INDIVIDUALLY_ARCHIVED_NOTES), ["solo.md"]);
    }

    #[test]
    fn space_connections_includes_linked_tagged_and_isolated_notes() {
        let conn = Connection::open_in_memory().unwrap();
        ensure_schema(&conn).unwrap();

        for (id, title) in [
            ("notes/alpha.md", "Alpha"),
            ("notes/beta.md", "Beta"),
            ("notes/tagged.md", "Tagged"),
            ("notes/isolated.md", "Isolated"),
        ] {
            insert_note(&conn, id, title);
        }
        conn.execute(
            "INSERT INTO links(from_id, to_id, to_title, kind) VALUES(?, ?, NULL, 'note')",
            rusqlite::params!["notes/alpha.md", "notes/beta.md"],
        )
        .unwrap();
        for note_id in ["notes/alpha.md", "notes/tagged.md"] {
            conn.execute(
                "INSERT INTO tags(note_id, tag, is_explicit) VALUES(?, 'project', 1)",
                [note_id],
            )
            .unwrap();
        }

        let graph = space_connections_for_conn(&conn).unwrap();
        assert_eq!(graph.nodes.len(), 4);
        assert_eq!(graph.edges.len(), 1);
        assert_eq!(graph.edges[0].kind, SpaceConnectionKind::Link);
        assert_eq!(graph.tags.len(), 1);
        assert_eq!(graph.tag_edges.len(), 2);
        conn.execute(
            "INSERT INTO note_properties(note_id, key, value_type, value_text, value_json) VALUES('notes/alpha.md', 'archived', 'checkbox', 'true', 'true')",
            [],
        ).unwrap();
        let active_graph = space_connections_for_conn(&conn).unwrap();
        assert_eq!(active_graph.nodes.len(), 3);
        assert!(active_graph.edges.is_empty());
        assert_eq!(active_graph.tags[0].note_count, 1);
        assert_eq!(active_graph.tag_edges.len(), 1);
        assert!(active_graph
            .nodes
            .iter()
            .all(|node| node.id != "notes/alpha.md"));
        assert!(graph
            .nodes
            .iter()
            .any(|node| node.id == "notes/isolated.md"));
    }

    #[test]
    fn space_connections_returns_all_notes_sorted_by_title() {
        let conn = Connection::open_in_memory().unwrap();
        ensure_schema(&conn).unwrap();

        for (id, title) in [
            ("notes/high.md", "High"),
            ("notes/medium.md", "Medium"),
            ("notes/low.md", "Low"),
            ("notes/zero.md", "Zero"),
        ] {
            insert_note(&conn, id, title);
        }
        for (from_id, to_id) in [
            ("notes/high.md", "notes/medium.md"),
            ("notes/high.md", "notes/low.md"),
            ("notes/medium.md", "notes/high.md"),
        ] {
            conn.execute(
                "INSERT INTO links(from_id, to_id, to_title, kind) VALUES(?, ?, NULL, 'note')",
                rusqlite::params![from_id, to_id],
            )
            .unwrap();
        }
        for tag in ["one", "two"] {
            conn.execute(
                "INSERT INTO tags(note_id, tag, is_explicit) VALUES('notes/high.md', ?, 1)",
                [tag],
            )
            .unwrap();
        }

        let graph = space_connections_for_conn(&conn).unwrap();
        let node_ids = graph
            .nodes
            .iter()
            .map(|node| node.id.as_str())
            .collect::<Vec<_>>();
        assert_eq!(graph.nodes.len(), 4);
        assert_eq!(
            node_ids,
            vec![
                "notes/high.md",
                "notes/low.md",
                "notes/medium.md",
                "notes/zero.md"
            ]
        );
        assert!(node_ids.contains(&"notes/zero.md"));
    }

    #[test]
    fn space_connections_excludes_edges_with_missing_endpoints() {
        let conn = Connection::open_in_memory().unwrap();
        ensure_schema(&conn).unwrap();
        insert_note(&conn, "notes/source.md", "Source");

        conn.execute(
            "INSERT INTO links(from_id, to_id, to_title, kind) VALUES(?, ?, NULL, 'note')",
            rusqlite::params!["notes/source.md", "notes/missing.md"],
        )
        .unwrap();

        let graph = space_connections_for_conn(&conn).unwrap();
        assert!(graph.edges.is_empty());
        assert_eq!(graph.nodes.len(), 1);
    }

    #[test]
    fn space_connections_returns_explicit_tags_and_excludes_people_and_virtual_tags() {
        let conn = Connection::open_in_memory().unwrap();
        ensure_schema(&conn).unwrap();
        insert_note(&conn, "notes/tagged.md", "Tagged");

        for (tag, is_explicit) in [
            ("work".to_string(), 1),
            ("alpha".to_string(), 1),
            (format!("{PEOPLE_TAG_NAMESPACE}ada"), 1),
            ("virtual-parent".to_string(), 0),
        ] {
            conn.execute(
                "INSERT INTO tags(note_id, tag, is_explicit) VALUES('notes/tagged.md', ?, ?)",
                rusqlite::params![tag, is_explicit],
            )
            .unwrap();
        }

        let graph = space_connections_for_conn(&conn).unwrap();
        let titles = graph
            .tags
            .iter()
            .map(|tag| tag.title.as_str())
            .collect::<Vec<_>>();
        assert_eq!(titles, ["#alpha", "#work"]);
        assert_eq!(graph.tag_edges.len(), 2);
    }

    #[test]
    fn space_connections_includes_relationship_edges() {
        let conn = Connection::open_in_memory().unwrap();
        ensure_schema(&conn).unwrap();
        insert_note(&conn, "notes/source.md", "Source");
        insert_note(&conn, "notes/target.md", "Target");

        conn.execute(
            "INSERT INTO note_relationships(from_id, field_key, to_id, to_title, target_title, ordinal)
             VALUES(?, 'related', ?, NULL, 'Target', 0)",
            rusqlite::params!["notes/source.md", "notes/target.md"],
        )
        .unwrap();

        let graph = space_connections_for_conn(&conn).unwrap();
        assert_eq!(graph.edges.len(), 1);
        assert_eq!(graph.edges[0].kind, SpaceConnectionKind::Relationship);
        assert_eq!(graph.edges[0].from_id, "notes/source.md");
        assert_eq!(graph.edges[0].to_id, "notes/target.md");
    }
}

use rusqlite::Connection;

use crate::index::tags::{parse_frontmatter_tags, PEOPLE_TAG_NAMESPACE};

use super::details::task_details;
use super::lines::markdown_lines;
use super::parse::{checklist_items_in, summarize_items};
use super::types::NoteTaskSummaryItem;

pub fn query_note_checklist_summaries(
    conn: &Connection,
    note_paths: &[String],
) -> Result<Vec<NoteTaskSummaryItem>, String> {
    if note_paths.is_empty() {
        return Ok(Vec::new());
    }

    let placeholders = std::iter::repeat_n("?", note_paths.len())
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!(
        "SELECT path, checklist_total, checklist_completed
         FROM notes
         WHERE id IN ({placeholders})
           AND checklist_total > 0"
    );

    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let mut rows = stmt
        .query(rusqlite::params_from_iter(note_paths.iter()))
        .map_err(|e| e.to_string())?;

    let mut out = Vec::new();
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let note_path = row.get::<_, String>(0).map_err(|e| e.to_string())?;
        let total_count: u32 = row.get(1).map_err(|e| e.to_string())?;
        let completed_count: u32 = row.get(2).map_err(|e| e.to_string())?;
        out.push(NoteTaskSummaryItem {
            note_path,
            total_count,
            completed_count,
            open_count: total_count.saturating_sub(completed_count),
        });
    }

    Ok(out)
}

fn note_frontmatter_tags(markdown: &str) -> Vec<String> {
    parse_frontmatter_tags(markdown)
        .into_iter()
        .filter(|tag| !tag.starts_with(PEOPLE_TAG_NAMESPACE))
        .collect()
}

fn json<T: serde::Serialize>(value: &T) -> Result<String, String> {
    serde_json::to_string(value).map_err(|e| e.to_string())
}

pub(crate) struct ParsedChecklistItem {
    pub start: usize,
    pub indent: usize,
    pub status: String,
    pub status_kind: &'static str,
    pub text: String,
    pub title: String,
    pub heading: Option<String>,
    pub due: Option<String>,
    pub priority: Option<u8>,
    pub completion: Option<String>,
    pub cancelled: Option<String>,
    pub tags_json: String,
    pub invalid_json: String,
    pub parent_start: Option<usize>,
}

pub(crate) struct ParsedNoteChecklists {
    pub items: Vec<ParsedChecklistItem>,
    pub note_tags_json: String,
    pub total: u32,
    pub completed: u32,
}

pub(crate) fn parse_note_checklist_items(markdown: &str) -> Result<ParsedNoteChecklists, String> {
    let lines = markdown_lines(markdown);
    let raw_items = checklist_items_in(&lines);
    let (total, completed) = summarize_items(&raw_items);
    if raw_items.is_empty() {
        return Ok(ParsedNoteChecklists {
            items: Vec::new(),
            note_tags_json: "[]".to_string(),
            total,
            completed,
        });
    }
    let note_tags_json = json(&note_frontmatter_tags(markdown))?;
    let mut parsed = Vec::with_capacity(raw_items.len());
    for item in raw_items.iter().filter(|item| !item.moved) {
        let details = task_details(markdown, item);
        parsed.push(ParsedChecklistItem {
            start: item.start,
            indent: item.indent,
            status: item.status.to_string(),
            status_kind: item.status_kind.as_str(),
            text: item.text.clone(),
            title: details.title,
            heading: item.heading.clone(),
            due: details.due,
            priority: details.priority,
            completion: details.completion,
            cancelled: details.cancelled,
            tags_json: json(&details.tags)?,
            invalid_json: json(&details.invalid)?,
            parent_start: item.parent.map(|parent| raw_items[parent].start),
        });
    }
    Ok(ParsedNoteChecklists {
        items: parsed,
        note_tags_json,
        total,
        completed,
    })
}

pub(crate) fn insert_parsed_checklist_items(
    conn: &Connection,
    note_id: &str,
    parsed: &ParsedNoteChecklists,
) -> Result<(), String> {
    if parsed.items.is_empty() {
        return Ok(());
    }
    let mut stmt = conn
        .prepare_cached(
            "INSERT INTO checklist_items(
               note_id, start, indent, status, status_kind, text, title, heading, due, priority,
               completion, cancelled, tags, note_tags, invalid, parent_start
             ) VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .map_err(|e| e.to_string())?;
    for item in &parsed.items {
        stmt.execute(rusqlite::params![
            note_id,
            item.start,
            item.indent,
            item.status,
            item.status_kind,
            item.text,
            item.title,
            item.heading,
            item.due,
            item.priority,
            item.completion,
            item.cancelled,
            item.tags_json,
            parsed.note_tags_json,
            item.invalid_json,
            item.parent_start,
        ])
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
pub(crate) fn reindex_note_checklist_items(
    conn: &Connection,
    note_id: &str,
    markdown: &str,
) -> Result<(u32, u32), String> {
    let parsed = parse_note_checklist_items(markdown)?;
    let mut del = conn
        .prepare_cached("DELETE FROM checklist_items WHERE note_id = ?")
        .map_err(|e| e.to_string())?;
    del.execute([note_id]).map_err(|e| e.to_string())?;
    insert_parsed_checklist_items(conn, note_id, &parsed)?;
    Ok((parsed.total, parsed.completed))
}

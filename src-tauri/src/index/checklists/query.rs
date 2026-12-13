use rusqlite::types::Value;
use rusqlite::{Connection, Row};

use crate::notes::archive::ACTIVE_NOTES;

use super::api::{TaskQueryRequest, TaskRecord, TaskView};
use super::filters::TaskFilter;
use super::types::TaskStatusKind;

struct TaskRow {
    record: TaskRecord,
    note_tags: Vec<String>,
}

fn view_clause(request: &TaskQueryRequest) -> (String, Vec<Value>) {
    const OPEN: &str = "ci.status_kind IN ('todo', 'in_progress')";
    match request.view {
        TaskView::Today => (
            format!(
                "({OPEN} AND ci.due IS NOT NULL AND ci.due <= ?)
                 OR (ci.status_kind = 'done' AND ci.completion = ?)"
            ),
            vec![request.today.clone().into(), request.today.clone().into()],
        ),
        TaskView::Upcoming => (format!("{OPEN} AND ci.due IS NOT NULL"), Vec::new()),
        TaskView::All if request.filters.include_done => ("1 = 1".to_string(), Vec::new()),
        TaskView::All => (OPEN.to_string(), Vec::new()),
        TaskView::Done => (
            "ci.status_kind IN ('done', 'cancelled')".to_string(),
            Vec::new(),
        ),
    }
}

fn json_list<T: serde::de::DeserializeOwned>(raw: &str) -> Result<Vec<T>, String> {
    if raw == "[]" || raw.is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str(raw).map_err(|e| e.to_string())
}

fn updated_ms(updated: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(updated).map_or(0, |time| time.timestamp_millis())
}

fn task_row(row: &Row<'_>, last_updated: &mut (String, i64)) -> Result<TaskRow, String> {
    let get_err = |e: rusqlite::Error| e.to_string();
    let status: String = row.get(6).map_err(get_err)?;
    let updated: String = row.get(3).map_err(get_err)?;
    let note_updated_ms = if last_updated.0 == updated {
        last_updated.1
    } else {
        let parsed = updated_ms(&updated);
        last_updated.0 = updated;
        last_updated.1 = parsed;
        parsed
    };
    let record = TaskRecord {
        note_path: row.get(0).map_err(get_err)?,
        note_title: row.get(1).map_err(get_err)?,
        note_etag: row.get(2).map_err(get_err)?,
        note_updated_ms,
        start: row.get(4).map_err(get_err)?,
        indent: row.get(5).map_err(get_err)?,
        status_kind: TaskStatusKind::from_status(status.chars().next().unwrap_or(' ')),
        status,
        text: row.get(7).map_err(get_err)?,
        title: row.get(8).map_err(get_err)?,
        heading: row.get(9).map_err(get_err)?,
        due: row.get(10).map_err(get_err)?,
        priority: row.get(11).map_err(get_err)?,
        completion: row.get(12).map_err(get_err)?,
        cancelled: row.get(13).map_err(get_err)?,
        tags: json_list(&row.get::<_, String>(14).map_err(get_err)?)?,
        invalid: json_list(&row.get::<_, String>(16).map_err(get_err)?)?,
        parent_start: row.get(17).map_err(get_err)?,
        subtask_total: row.get(18).map_err(get_err)?,
        subtask_done: row.get(19).map_err(get_err)?,
    };
    Ok(TaskRow {
        record,
        note_tags: json_list(&row.get::<_, String>(15).map_err(get_err)?)?,
    })
}

fn note_paths_clause(note_paths: &[String], values: &mut Vec<Value>) -> String {
    if note_paths.is_empty() {
        return String::new();
    }
    values.extend(note_paths.iter().cloned().map(Value::from));
    let placeholders = vec!["?"; note_paths.len()].join(", ");
    format!(" AND n.id IN ({placeholders})")
}

pub(crate) fn query_tasks(
    conn: &Connection,
    request: &TaskQueryRequest,
) -> Result<Vec<TaskRecord>, String> {
    let filter = TaskFilter::new(&request.filters);
    let (view_sql, mut values) = view_clause(request);
    let note_sql = note_paths_clause(&request.filters.note_paths, &mut values);
    let sql = format!(
        "SELECT n.id, n.title, n.etag, n.updated, ci.start, ci.indent, ci.status, ci.text,
                ci.title, ci.heading, ci.due, ci.priority, ci.completion, ci.cancelled, ci.tags,
                ci.note_tags, ci.invalid, ci.parent_start,
                COALESCE(sub.subtask_total, 0),
                COALESCE(sub.subtask_done, 0)
         FROM checklist_items ci
         JOIN notes n ON n.id = ci.note_id
         LEFT JOIN (
             SELECT note_id,
                    parent_start,
                    SUM(CASE WHEN status_kind != 'cancelled' THEN 1 ELSE 0 END) AS subtask_total,
                    SUM(CASE WHEN status_kind = 'done' THEN 1 ELSE 0 END) AS subtask_done
             FROM checklist_items
             WHERE parent_start IS NOT NULL
             GROUP BY note_id, parent_start
         ) sub ON sub.note_id = ci.note_id AND sub.parent_start = ci.start
         WHERE {ACTIVE_NOTES} AND ({view_sql}){note_sql}
         ORDER BY n.id ASC, ci.start ASC"
    );
    let mut stmt = conn.prepare_cached(&sql).map_err(|e| e.to_string())?;
    let mut rows = stmt
        .query(rusqlite::params_from_iter(values.iter()))
        .map_err(|e| e.to_string())?;
    let mut records = Vec::new();
    let mut last_updated = (String::new(), 0i64);
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let task = task_row(row, &mut last_updated)?;
        if filter.matches(&task.record, &task.note_tags) {
            records.push(task.record);
        }
    }
    Ok(records)
}

use std::sync::Arc;

use super::{TaskRecord, TaskStatusKind};

pub(crate) fn task(note_path: &str, start: usize, title: &str) -> Arc<TaskRecord> {
    Arc::new(TaskRecord {
        note_path: note_path.to_string(),
        note_title: String::new(),
        note_etag: String::new(),
        note_updated_ms: 0,
        start,
        indent: 0,
        status: " ".to_string(),
        status_kind: TaskStatusKind::Todo,
        text: title.to_string(),
        title: title.to_string(),
        heading: None,
        due: None,
        priority: None,
        completion: None,
        cancelled: None,
        tags: Vec::new(),
        invalid: Vec::new(),
        parent_start: None,
        subtask_total: 0,
        subtask_done: 0,
    })
}

pub(crate) fn edited(
    record: Arc<TaskRecord>,
    edit: impl FnOnce(&mut TaskRecord),
) -> Arc<TaskRecord> {
    let mut record = Arc::unwrap_or_clone(record);
    edit(&mut record);
    Arc::new(record)
}

pub(crate) fn due(record: Arc<TaskRecord>, day: &str) -> Arc<TaskRecord> {
    edited(record, |record| record.due = Some(day.to_string()))
}

pub(crate) fn closed(record: Arc<TaskRecord>, day: Option<&str>) -> Arc<TaskRecord> {
    edited(record, |record| {
        record.status = "x".to_string();
        record.status_kind = TaskStatusKind::Done;
        record.completion = day.map(str::to_string);
    })
}

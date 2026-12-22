use std::collections::HashSet;
use std::sync::Arc;

use chrono::NaiveDate;

use super::identity::find_same_task;
use super::records::tasks_in_notes;
use super::TaskRecord;
use crate::dates::iso_date;
use crate::index::checklists::api::{
    TaskEdit, TaskFieldEdits, TaskUpdateBatchRequest, TaskWriteOutcome,
};
use crate::index::checklists::commands::tasks_update_batch;
use crate::Core;

#[derive(Clone, Debug)]
pub struct TaskChange {
    pub record: Arc<TaskRecord>,
    pub status: Option<String>,
    pub fields: Option<TaskFieldEdits>,
    pub title: Option<String>,
    pub skip_subtasks: bool,
}

impl TaskChange {
    pub fn of(record: Arc<TaskRecord>) -> Self {
        Self {
            record,
            status: None,
            fields: None,
            title: None,
            skip_subtasks: false,
        }
    }

    fn edit(&self, target: &TaskRecord) -> TaskEdit {
        TaskEdit {
            note_path: target.note_path.clone(),
            etag: target.note_etag.clone(),
            start: target.start,
            text: target.text.clone(),
            set_status: self.status.clone(),
            set_fields: self.fields.clone(),
            set_title: self.title.clone(),
            skip_subtasks: self.skip_subtasks,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TaskWriteError {
    #[error("the note changed since the list loaded")]
    Conflict,
    #[error("the task moved or changed in its note")]
    Missing,
    #[error("{0}")]
    Failed(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TaskWriteReport {
    pub index_failed: bool,
}

fn matched_edits(fresh: &[Arc<TaskRecord>], changes: &[TaskChange]) -> (Vec<TaskEdit>, bool) {
    let mut claimed = HashSet::new();
    let mut edits = Vec::new();
    let mut is_missing_some = false;
    for change in changes {
        if let Some(target) = find_same_task(fresh, &change.record, &claimed) {
            claimed.insert(target.key());
            edits.push(change.edit(&target));
        } else if find_same_task(fresh, &change.record, &HashSet::new()).is_none() {
            is_missing_some = true;
        }
    }
    (edits, is_missing_some)
}

pub fn tasks_apply_changes(
    core: &Core,
    window: &str,
    changes: &[TaskChange],
    today: NaiveDate,
) -> Result<TaskWriteReport, TaskWriteError> {
    if changes.is_empty() {
        return Ok(TaskWriteReport::default());
    }
    let note_paths: HashSet<String> = changes
        .iter()
        .map(|change| change.record.note_path.clone())
        .collect();
    let fresh = tasks_in_notes(core, window, note_paths.into_iter().collect(), today)
        .map_err(TaskWriteError::Failed)?;
    let (edits, is_missing_some) = matched_edits(&fresh, changes);
    if edits.is_empty() {
        return Err(TaskWriteError::Missing);
    }
    let root = core
        .space()
        .root_for_window(window)
        .map_err(TaskWriteError::Failed)?;
    let request = TaskUpdateBatchRequest {
        space_path: root.to_string_lossy().into_owned(),
        today: iso_date(today),
        edits,
    };
    let results = tasks_update_batch(core, window, request).map_err(TaskWriteError::Failed)?;
    let mut report = TaskWriteReport::default();
    let mut has_conflict = false;
    let mut failure = None;
    for result in results {
        match result.outcome {
            TaskWriteOutcome::Saved { .. } => {}
            TaskWriteOutcome::IndexFailed { .. } => report.index_failed = true,
            TaskWriteOutcome::Conflict => has_conflict = true,
            TaskWriteOutcome::Failed { message } => failure = failure.or(Some(message)),
        }
    }
    match failure {
        _ if has_conflict => Err(TaskWriteError::Conflict),
        Some(message) => Err(TaskWriteError::Failed(message)),
        None if is_missing_some => Err(TaskWriteError::Missing),
        None => Ok(report),
    }
}

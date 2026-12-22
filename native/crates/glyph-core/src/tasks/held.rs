use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use indexmap::IndexMap;

use super::changes::TaskChange;
use super::identity::{descendants_of, find_same_task, TaskKey};
use super::{TaskRecord, TaskStatusKind};
use crate::index::checklists::api::TaskFieldEdits;
use crate::index::checklists::types::TaskFieldKey;

pub const COMPLETION_HOLD: Duration = Duration::from_millis(1500);
pub const COMPLETION_COLLAPSE: Duration = Duration::from_millis(180);
pub const UNDO_NOTICE: Duration = Duration::from_millis(5000);

#[derive(Clone, Debug, PartialEq)]
pub struct HeldTask {
    pub original: Arc<TaskRecord>,
    pub next_status: TaskStatusKind,
    pub is_leaving: bool,
    pub is_written: bool,
    pub closed_subtasks: Vec<Arc<TaskRecord>>,
}

impl HeldTask {
    pub fn undo_changes(&self) -> Vec<TaskChange> {
        if !self.is_written {
            return Vec::new();
        }
        std::iter::once(&self.original)
            .chain(&self.closed_subtasks)
            .map(|record| restored(record))
            .collect()
    }
}

fn restored(record: &Arc<TaskRecord>) -> TaskChange {
    let is_valid = |key| !record.invalid.contains(&key);
    TaskChange {
        status: Some(record.status.clone()),
        fields: Some(TaskFieldEdits {
            completion: is_valid(TaskFieldKey::Completion).then(|| record.completion.clone()),
            cancelled: is_valid(TaskFieldKey::Cancelled).then(|| record.cancelled.clone()),
            ..Default::default()
        }),
        skip_subtasks: true,
        ..TaskChange::of(record.clone())
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HeldTasks(IndexMap<TaskKey, HeldTask>);

impl HeldTasks {
    pub fn get(&self, key: &TaskKey) -> Option<&HeldTask> {
        self.0.get(key)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn hold(&mut self, original: Arc<TaskRecord>, next_status: TaskStatusKind) -> TaskKey {
        let key = original.key();
        let task = HeldTask {
            original,
            next_status,
            is_leaving: false,
            is_written: false,
            closed_subtasks: Vec::new(),
        };
        self.0.insert(key.clone(), task);
        key
    }

    pub fn mark_written(&mut self, key: &TaskKey, note_tasks: &[Arc<TaskRecord>]) {
        if let Some(task) = self.0.get_mut(key) {
            task.is_written = true;
            if task.next_status == TaskStatusKind::Done {
                task.closed_subtasks = descendants_of(note_tasks, &task.original);
                task.closed_subtasks.retain(|record| record.is_open());
            }
        }
    }

    pub fn mark_leaving(&mut self, key: &TaskKey) {
        if let Some(task) = self.0.get_mut(key) {
            task.is_leaving = true;
        }
    }

    pub fn release(&mut self, key: &TaskKey) -> Option<HeldTask> {
        self.0.shift_remove(key)
    }

    pub fn release_all(&mut self) -> Vec<HeldTask> {
        std::mem::take(&mut self.0).into_values().collect()
    }

    pub fn applied_to(&self, records: &[Arc<TaskRecord>]) -> Vec<Arc<TaskRecord>> {
        if self.is_empty() {
            return records.to_vec();
        }
        let mut replaced: HashSet<TaskKey> = self.0.keys().cloned().collect();
        let mut settled = HashSet::new();
        for task in self.0.values() {
            let written: Vec<Arc<TaskRecord>> = records
                .iter()
                .filter(|record| record.status == task.next_status.marker())
                .cloned()
                .collect();
            if let Some(fresh) = find_same_task(&written, &task.original, &settled) {
                settled.insert(fresh.key());
            }
        }
        replaced.extend(settled);
        records
            .iter()
            .filter(|record| !replaced.contains(&record.key()))
            .chain(self.0.values().map(|task| &task.original))
            .cloned()
            .collect()
    }
}

pub fn undo_changes(tasks: &[HeldTask]) -> Vec<TaskChange> {
    let mut seen = HashSet::new();
    tasks
        .iter()
        .flat_map(HeldTask::undo_changes)
        .filter(|change| seen.insert(change.record.key()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tasks::test_records::{closed, edited, task};

    #[test]
    fn a_held_task_stays_in_place_of_its_finished_copy() {
        let original = task("a.md", 10, "Buy milk");
        let mut held = HeldTasks::default();
        let key = held.hold(original.clone(), TaskStatusKind::Done);
        let finished = closed(task("a.md", 14, "Buy milk"), Some("2026-08-19"));
        let other = task("a.md", 40, "Other");
        assert_eq!(
            held.applied_to(&[finished, other.clone()]),
            [other.clone(), original.clone()]
        );
        assert_eq!(held.applied_to(&[original.clone(), other]).len(), 2);
        assert!(held.release(&key).unwrap().undo_changes().is_empty());
        assert!(held.is_empty());
    }

    #[test]
    fn undo_restores_the_subtasks_that_were_open() {
        let child = |start, record: Arc<TaskRecord>| {
            edited(record, |record| {
                record.start = start;
                record.parent_start = Some(0);
            })
        };
        let parent = task("a.md", 0, "Parent");
        let notes = [
            parent.clone(),
            child(10, task("a.md", 10, "Open")),
            child(20, closed(task("a.md", 20, "Closed"), None)),
        ];
        let mut held = HeldTasks::default();
        let key = held.hold(parent, TaskStatusKind::Done);
        held.mark_written(&key, &notes);
        let changes = undo_changes(&held.release_all());
        let titles: Vec<&str> = changes
            .iter()
            .map(|change| change.record.title.as_str())
            .collect();
        assert_eq!(titles, ["Parent", "Open"]);
        assert!(changes.iter().all(|change| change.skip_subtasks));
    }
}

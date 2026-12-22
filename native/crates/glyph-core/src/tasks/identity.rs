use std::collections::HashSet;
use std::sync::Arc;

use super::TaskRecord;

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TaskKey {
    pub note_path: String,
    pub start: usize,
}

impl TaskRecord {
    pub fn key(&self) -> TaskKey {
        TaskKey {
            note_path: self.note_path.clone(),
            start: self.start,
        }
    }

    pub fn parent_key(&self) -> Option<TaskKey> {
        self.parent_start.map(|start| TaskKey {
            note_path: self.note_path.clone(),
            start,
        })
    }

    fn is_same_task(&self, other: &Self) -> bool {
        self.note_path == other.note_path
            && self.indent == other.indent
            && self.title == other.title
    }
}

pub fn find_same_task(
    records: &[Arc<TaskRecord>],
    target: &TaskRecord,
    claimed: &HashSet<TaskKey>,
) -> Option<Arc<TaskRecord>> {
    records
        .iter()
        .filter(|record| record.is_same_task(target) && !claimed.contains(&record.key()))
        .min_by_key(|record| {
            (
                record.text != target.text,
                record.start.abs_diff(target.start),
            )
        })
        .cloned()
}

pub fn descendants_of(records: &[Arc<TaskRecord>], parent: &TaskRecord) -> Vec<Arc<TaskRecord>> {
    let mut starts = HashSet::from([parent.start]);
    in_note_order(records, parent)
        .into_iter()
        .filter(|record| {
            let is_inside = record
                .parent_start
                .is_some_and(|start| starts.contains(&start));
            is_inside && starts.insert(record.start)
        })
        .collect()
}

pub fn children_of(records: &[Arc<TaskRecord>], parent: &TaskRecord) -> Vec<Arc<TaskRecord>> {
    let mut children = in_note_order(records, parent);
    children.retain(|record| record.parent_start == Some(parent.start));
    children
}

fn in_note_order(records: &[Arc<TaskRecord>], parent: &TaskRecord) -> Vec<Arc<TaskRecord>> {
    let mut in_note: Vec<Arc<TaskRecord>> = records
        .iter()
        .filter(|record| record.note_path == parent.note_path)
        .cloned()
        .collect();
    in_note.sort_by_key(|record| record.start);
    in_note
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tasks::test_records::task;

    #[test]
    fn a_moved_task_is_found_by_its_title() {
        let records = [task("a.md", 10, "Buy milk"), task("a.md", 90, "Buy milk")];
        let target = task("a.md", 80, "Buy milk");
        let none = HashSet::new();
        assert_eq!(find_same_task(&records, &target, &none).unwrap().start, 90);
        let claimed = HashSet::from([records[1].key()]);
        assert_eq!(
            find_same_task(&records, &target, &claimed).unwrap().start,
            10
        );
        let other = task("b.md", 80, "Buy milk");
        assert_eq!(find_same_task(&records, &other, &none), None);
    }

    #[test]
    fn descendants_include_every_level() {
        let child = |start, parent| {
            let mut record = (*task("a.md", start, "Child")).clone();
            record.parent_start = Some(parent);
            Arc::new(record)
        };
        let parent = task("a.md", 0, "Parent");
        let records = [child(20, 10), child(10, 0), parent.clone(), child(40, 30)];
        let starts = |records: Vec<Arc<TaskRecord>>| -> Vec<usize> {
            records.iter().map(|record| record.start).collect()
        };
        assert_eq!(starts(descendants_of(&records, &parent)), [10, 20]);
        assert_eq!(starts(children_of(&records, &parent)), [10]);
    }
}

use std::cmp::{Ordering, Reverse};
use std::sync::Arc;

use super::display::TaskOrderBy;
use super::TaskRecord;
use crate::text_order::compare_natural;

pub fn compare_note_order(left: &TaskRecord, right: &TaskRecord) -> Ordering {
    compare_natural(&left.note_path, &right.note_path).then_with(|| left.start.cmp(&right.start))
}

fn due_key(record: &TaskRecord) -> (bool, Option<&str>) {
    (record.due.is_none(), record.due.as_deref())
}

pub fn sort_tasks(records: &mut Vec<Arc<TaskRecord>>, order_by: TaskOrderBy) {
    match order_by {
        TaskOrderBy::Note => records.sort_by(|left, right| compare_note_order(left, right)),
        TaskOrderBy::Due => records.sort_by(|left, right| {
            due_key(left)
                .cmp(&due_key(right))
                .then_with(|| compare_note_order(left, right))
        }),
        TaskOrderBy::Priority => records.sort_by(|left, right| {
            right
                .priority
                .cmp(&left.priority)
                .then_with(|| compare_note_order(left, right))
        }),
        TaskOrderBy::Title => {
            let mut titled: Vec<(String, Arc<TaskRecord>)> = records
                .drain(..)
                .map(|record| (record.display_title(), record))
                .collect();
            titled.sort_by(|(left_title, left), (right_title, right)| {
                compare_natural(left_title, right_title)
                    .then_with(|| compare_note_order(left, right))
            });
            records.extend(titled.into_iter().map(|(_, record)| record));
        }
    }
}

pub fn sort_by_due_then_priority(records: &mut [Arc<TaskRecord>]) {
    records.sort_by(|left, right| {
        due_key(left)
            .cmp(&due_key(right))
            .then_with(|| Reverse(left.priority).cmp(&Reverse(right.priority)))
            .then_with(|| compare_note_order(left, right))
    });
}

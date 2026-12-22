use std::cmp::Ordering;
use std::sync::Arc;

use chrono::NaiveDate;
use indexmap::IndexMap;

use super::day::due_bucket;
use super::rows::SectionLabel;
use crate::rel_path::parent_dir;
use crate::tasks::display::TaskGroupBy;
use crate::tasks::priority::PriorityLevel;
use crate::tasks::{TaskRecord, TaskStatusKind};
use crate::text_order::compare_natural;

pub(super) struct TaskGroup {
    pub id: String,
    pub label: SectionLabel,
    pub members: Vec<Arc<TaskRecord>>,
    rank: Rank,
}

enum Rank {
    Position(usize),
    Name(String),
    Last,
}

impl Rank {
    fn compare(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Name(left), Self::Name(right)) => compare_natural(left, right),
            (Self::Position(left), Self::Position(right)) => left.cmp(right),
            (Self::Last, Self::Last) => Ordering::Equal,
            (Self::Last, _) => Ordering::Greater,
            (_, Self::Last) => Ordering::Less,
            (Self::Position(_), Self::Name(_)) => Ordering::Less,
            (Self::Name(_), Self::Position(_)) => Ordering::Greater,
        }
    }
}

fn status_rank(status: TaskStatusKind) -> usize {
    match status {
        TaskStatusKind::InProgress => 0,
        TaskStatusKind::Todo => 1,
        TaskStatusKind::Done => 2,
        TaskStatusKind::Cancelled => 3,
    }
}

type GroupSeed = (String, SectionLabel, Rank);

fn seeds(record: &TaskRecord, group_by: TaskGroupBy, today: NaiveDate) -> Vec<GroupSeed> {
    let seed = match group_by {
        TaskGroupBy::None => return Vec::new(),
        TaskGroupBy::Note => (
            format!("note:{}", record.note_path),
            SectionLabel::Note {
                title: record.display_note_title().to_string(),
                folder: parent_dir(&record.note_path).to_string(),
            },
            Rank::Name(record.note_path.clone()),
        ),
        TaskGroupBy::Status => (
            format!("status:{}", record.status_kind.as_str()),
            SectionLabel::Status(record.status_kind),
            Rank::Position(status_rank(record.status_kind)),
        ),
        TaskGroupBy::Due => {
            let bucket = due_bucket(record.due.as_deref(), today);
            (
                format!("due:{bucket}"),
                SectionLabel::Due(bucket),
                Rank::Position(bucket as usize),
            )
        }
        TaskGroupBy::Priority => {
            let level = PriorityLevel::of(record.priority);
            (
                format!("priority:{level}"),
                SectionLabel::Priority(record.priority),
                Rank::Position(level as usize),
            )
        }
        TaskGroupBy::Tag if record.tags.is_empty() => {
            ("tag:".to_string(), SectionLabel::NoTags, Rank::Last)
        }
        TaskGroupBy::Tag => {
            return record
                .tags
                .iter()
                .map(|tag| {
                    let id = format!("tag:{tag}");
                    (id, SectionLabel::Tag(tag.clone()), Rank::Name(tag.clone()))
                })
                .collect()
        }
    };
    vec![seed]
}

pub(super) fn group_tasks(
    records: &[Arc<TaskRecord>],
    group_by: TaskGroupBy,
    today: NaiveDate,
) -> Vec<TaskGroup> {
    let mut groups: IndexMap<String, TaskGroup> = IndexMap::new();
    for record in records {
        for (id, label, rank) in seeds(record, group_by, today) {
            groups
                .entry(id.clone())
                .or_insert_with(|| TaskGroup {
                    id,
                    label,
                    members: Vec::new(),
                    rank,
                })
                .members
                .push(record.clone());
        }
    }
    let mut groups: Vec<TaskGroup> = groups.into_values().collect();
    groups.sort_by(|left, right| left.rank.compare(&right.rank));
    groups
}

use std::sync::Arc;

use chrono::NaiveDate;

use crate::string_enum::string_enum;
use crate::tasks::{TaskRecord, TaskStatusKind};

string_enum! {
    pub enum DueBucket {
        Overdue => "overdue",
        Today => "today",
        Tomorrow => "tomorrow",
        Week => "week",
        Later => "later",
        None => "none",
    }
}

string_enum! {
    pub enum DoneBucket {
        Today => "today",
        Yesterday => "yesterday",
        ThisWeek => "thisWeek",
        Earlier => "earlier",
    }
}

string_enum! {
    pub enum EmptyTasks {
        Today => "today",
        None => "none",
        Filtered => "filtered",
        Done => "done",
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SectionLabel {
    Overdue,
    Today,
    Day(NaiveDate),
    Month(NaiveDate),
    Done(DoneBucket),
    Note { title: String, folder: String },
    Status(TaskStatusKind),
    Due(DueBucket),
    Priority(Option<u8>),
    Tag(String),
    NoTags,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TaskSection {
    pub id: String,
    pub label: SectionLabel,
    pub count: Option<usize>,
    pub reschedule: Vec<Arc<TaskRecord>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TaskItem {
    pub id: String,
    pub record: Arc<TaskRecord>,
    pub depth: usize,
    pub show_note: bool,
    pub show_date: bool,
    pub subtasks_inline: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TaskRow {
    Section(TaskSection),
    Task(TaskItem),
    Add { due: NaiveDate },
    CompletedFooter { count: usize, is_expanded: bool },
    Empty(EmptyTasks),
}

impl TaskRow {
    pub fn id(&self) -> String {
        match self {
            Self::Section(section) => section.id.clone(),
            Self::Task(item) => item.id.clone(),
            Self::Add { due } => format!("add:{due}"),
            Self::CompletedFooter { .. } => "footer:completed".to_string(),
            Self::Empty(variant) => format!("empty:{variant}"),
        }
    }
}

pub(super) fn item_id(scope: &str, record: &TaskRecord) -> String {
    format!("task:{scope}:{}\0{}", record.note_path, record.start)
}

pub(super) fn section(id: &str, label: SectionLabel, count: Option<usize>) -> TaskRow {
    TaskRow::Section(TaskSection {
        id: format!("section:{id}"),
        label,
        count,
        reschedule: Vec::new(),
    })
}

pub(super) fn overdue_section(records: &[Arc<TaskRecord>]) -> TaskRow {
    TaskRow::Section(TaskSection {
        id: "section:overdue".to_string(),
        label: SectionLabel::Overdue,
        count: Some(records.len()),
        reschedule: records.to_vec(),
    })
}

pub(super) fn items<'a>(
    records: &'a [Arc<TaskRecord>],
    scope: &'a str,
    show_date: bool,
) -> impl Iterator<Item = TaskRow> + 'a {
    records.iter().map(move |record| {
        TaskRow::Task(TaskItem {
            id: item_id(scope, record),
            record: record.clone(),
            depth: 0,
            show_note: true,
            show_date,
            subtasks_inline: false,
        })
    })
}

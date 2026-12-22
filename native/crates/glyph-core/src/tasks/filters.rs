use serde::Serialize;

use super::TaskStatusKind;
use crate::index::checklists::api::TaskQueryFilters;
use crate::string_enum::string_enum;

string_enum! {
    pub enum TaskFilterKind {
        Note => "note",
        Folder => "folder",
        Tag => "tag",
        Status => "status",
        Priority => "priority",
        DueBefore => "dueBefore",
        DueAfter => "dueAfter",
        DueNone => "dueNone",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterOperator {
    In,
    Is,
}

impl TaskFilterKind {
    pub fn operator(self) -> Option<FilterOperator> {
        match self {
            Self::Note | Self::Folder => Some(FilterOperator::In),
            Self::Tag | Self::Status | Self::Priority => Some(FilterOperator::Is),
            Self::DueBefore | Self::DueAfter | Self::DueNone => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct TaskFilters {
    pub note_paths: Vec<String>,
    pub folder_prefixes: Vec<String>,
    pub tags: Vec<String>,
    pub statuses: Vec<TaskStatusKind>,
    pub priorities: Vec<u8>,
    pub include_no_priority: bool,
    pub due_before: Option<String>,
    pub due_after: Option<String>,
    pub due_none: bool,
}

impl TaskFilters {
    pub fn has(&self, kind: TaskFilterKind) -> bool {
        match kind {
            TaskFilterKind::Note => !self.note_paths.is_empty(),
            TaskFilterKind::Folder => !self.folder_prefixes.is_empty(),
            TaskFilterKind::Tag => !self.tags.is_empty(),
            TaskFilterKind::Status => !self.statuses.is_empty(),
            TaskFilterKind::Priority => !self.priorities.is_empty() || self.include_no_priority,
            TaskFilterKind::DueBefore => self.due_before.is_some(),
            TaskFilterKind::DueAfter => self.due_after.is_some(),
            TaskFilterKind::DueNone => self.due_none,
        }
    }

    pub fn is_empty(&self) -> bool {
        TaskFilterKind::ALL.iter().all(|kind| !self.has(*kind))
    }

    pub fn clear(&mut self, kind: TaskFilterKind) {
        match kind {
            TaskFilterKind::Note => self.note_paths.clear(),
            TaskFilterKind::Folder => self.folder_prefixes.clear(),
            TaskFilterKind::Tag => self.tags.clear(),
            TaskFilterKind::Status => self.statuses.clear(),
            TaskFilterKind::Priority => {
                self.priorities.clear();
                self.include_no_priority = false;
            }
            TaskFilterKind::DueBefore => self.due_before = None,
            TaskFilterKind::DueAfter => self.due_after = None,
            TaskFilterKind::DueNone => self.due_none = false,
        }
    }

    pub fn shows_templates(&self) -> bool {
        self.has(TaskFilterKind::Folder) || self.has(TaskFilterKind::Note)
    }

    pub fn to_query(&self, include_done: bool) -> TaskQueryFilters {
        let filters = self.clone();
        TaskQueryFilters {
            note_paths: filters.note_paths,
            folder_prefixes: filters.folder_prefixes,
            tags: filters.tags,
            statuses: filters.statuses,
            priorities: filters.priorities,
            include_no_priority: filters.include_no_priority,
            due_before: filters.due_before,
            due_after: filters.due_after,
            due_none: filters.due_none,
            include_done,
        }
    }
}

pub fn toggle_value<T: PartialEq>(values: &mut Vec<T>, value: T) {
    match values.iter().position(|item| *item == value) {
        Some(index) => {
            values.remove(index);
        }
        None => values.push(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clearing_the_last_filter_leaves_none() {
        let mut filters = TaskFilters {
            include_no_priority: true,
            ..Default::default()
        };
        toggle_value(&mut filters.priorities, 3);
        toggle_value(&mut filters.priorities, 4);
        toggle_value(&mut filters.priorities, 3);
        assert_eq!(filters.priorities, [4]);
        assert!(filters.has(TaskFilterKind::Priority));
        filters.clear(TaskFilterKind::Priority);
        assert!(filters.is_empty());
    }
}

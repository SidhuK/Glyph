use super::{TaskRecord, TaskStatusKind};

impl TaskStatusKind {
    pub const ALL: [Self; 4] = [Self::Todo, Self::InProgress, Self::Done, Self::Cancelled];

    pub fn marker(self) -> &'static str {
        match self {
            Self::Todo => " ",
            Self::InProgress => "/",
            Self::Done => "x",
            Self::Cancelled => "-",
        }
    }
}

impl TaskRecord {
    pub fn is_open(&self) -> bool {
        self.status_kind.is_open()
    }

    pub fn toggled_status(&self) -> TaskStatusKind {
        if self.is_open() {
            TaskStatusKind::Done
        } else {
            TaskStatusKind::Todo
        }
    }
}

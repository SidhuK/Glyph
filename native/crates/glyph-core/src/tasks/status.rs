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

    pub fn of_marker(marker: &str) -> Self {
        marker.chars().next().map_or(Self::Todo, Self::from_status)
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

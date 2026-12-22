use std::sync::Arc;

use super::display::TaskOrderBy;
use super::sort::sort_tasks;
use super::views::visible_tasks;
use super::{TaskRecord, TaskStatusKind};

pub const BOARD_LANES: [TaskStatusKind; 3] = [
    TaskStatusKind::Todo,
    TaskStatusKind::InProgress,
    TaskStatusKind::Done,
];

#[derive(Clone, Debug, PartialEq)]
pub struct TaskBoardLane {
    pub status: TaskStatusKind,
    pub records: Vec<Arc<TaskRecord>>,
}

pub fn task_board_lanes(records: &[Arc<TaskRecord>], order_by: TaskOrderBy) -> Vec<TaskBoardLane> {
    let on_board: Vec<Arc<TaskRecord>> = records
        .iter()
        .filter(|record| BOARD_LANES.contains(&record.status_kind))
        .cloned()
        .collect();
    let mut ordered = visible_tasks(&on_board, false);
    sort_tasks(&mut ordered, order_by);
    BOARD_LANES
        .map(|status| TaskBoardLane {
            status,
            records: ordered
                .iter()
                .filter(|record| record.status_kind == status)
                .cloned()
                .collect(),
        })
        .to_vec()
}

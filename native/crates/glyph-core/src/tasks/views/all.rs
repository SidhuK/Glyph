use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use chrono::NaiveDate;

use super::groups::group_tasks;
use super::rows::{item_id, section, EmptyTasks, TaskItem, TaskRow};
use crate::tasks::display::{TaskDisplay, TaskGroupBy};
use crate::tasks::identity::TaskKey;
use crate::tasks::sort::sort_tasks;
use crate::tasks::TaskRecord;

const MAX_TASK_DEPTH: usize = 4;

pub fn visible_tasks(records: &[Arc<TaskRecord>], show_subtasks: bool) -> Vec<Arc<TaskRecord>> {
    if show_subtasks {
        return records.to_vec();
    }
    let present: HashSet<TaskKey> = records.iter().map(|record| record.key()).collect();
    records
        .iter()
        .filter(|record| {
            record
                .parent_key()
                .is_none_or(|parent| !present.contains(&parent))
        })
        .cloned()
        .collect()
}

struct Nesting<'a> {
    scope: &'a str,
    display: &'a TaskDisplay,
    children: HashMap<TaskKey, Vec<Arc<TaskRecord>>>,
    rows: Vec<TaskRow>,
}

impl Nesting<'_> {
    fn visit(&mut self, record: Arc<TaskRecord>, depth: usize) {
        let children = self.children.remove(&record.key()).unwrap_or_default();
        self.rows.push(TaskRow::Task(TaskItem {
            id: item_id(self.scope, &record),
            record,
            depth: depth.min(MAX_TASK_DEPTH),
            show_note: self.display.group_by != TaskGroupBy::Note,
            show_date: true,
            subtasks_inline: self.display.show_subtasks,
        }));
        for child in children {
            self.visit(child, depth + 1);
        }
    }
}

fn nested_rows(
    mut members: Vec<Arc<TaskRecord>>,
    display: &TaskDisplay,
    scope: &str,
) -> Vec<TaskRow> {
    sort_tasks(&mut members, display.order_by);
    let present: HashSet<TaskKey> = members.iter().map(|record| record.key()).collect();
    let mut roots = Vec::new();
    let mut children: HashMap<TaskKey, Vec<Arc<TaskRecord>>> = HashMap::new();
    for record in members {
        let parent = record
            .parent_key()
            .filter(|parent| display.show_subtasks && present.contains(parent));
        match parent {
            Some(parent) => children.entry(parent).or_default().push(record),
            None => roots.push(record),
        }
    }
    for siblings in children.values_mut() {
        siblings.sort_by_key(|record| record.start);
    }
    let mut nesting = Nesting {
        scope,
        display,
        children,
        rows: Vec::new(),
    };
    for root in roots {
        nesting.visit(root, 0);
    }
    nesting.rows
}

pub fn all_rows(
    records: &[Arc<TaskRecord>],
    display: &TaskDisplay,
    has_filters: bool,
    today: NaiveDate,
) -> Vec<TaskRow> {
    let shown = visible_tasks(records, display.show_subtasks);
    if shown.is_empty() {
        return vec![TaskRow::Empty(if has_filters {
            EmptyTasks::Filtered
        } else {
            EmptyTasks::None
        })];
    }
    if display.group_by == TaskGroupBy::None {
        return nested_rows(shown, display, "all");
    }
    group_tasks(&shown, display.group_by, today)
        .into_iter()
        .flat_map(|group| {
            let rows = nested_rows(group.members, display, &group.id);
            let header = section(&group.id, group.label, Some(rows.len()));
            std::iter::once(header).chain(rows)
        })
        .collect()
}

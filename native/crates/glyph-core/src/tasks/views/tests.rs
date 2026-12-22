use std::sync::Arc;

use chrono::{NaiveDate, Weekday};

use super::*;
use crate::dates::parse_iso_date;
use crate::tasks::board::task_board_lanes;
use crate::tasks::display::{TaskDisplay, TaskGroupBy, TaskOrderBy};
use crate::tasks::test_records::{closed, due, edited, task};
use crate::tasks::{TaskRecord, TaskStatusKind};

fn day(text: &str) -> NaiveDate {
    parse_iso_date(text).unwrap()
}

fn today() -> NaiveDate {
    day("2026-08-19")
}

fn outline(rows: &[TaskRow]) -> Vec<String> {
    rows.iter()
        .map(|row| match row {
            TaskRow::Section(section) => match section.count {
                Some(count) => format!("# {} {count}", section.id),
                None => format!("# {}", section.id),
            },
            TaskRow::Task(item) => format!("{}{}", "  ".repeat(item.depth), item.record.title),
            row => row.id(),
        })
        .collect()
}

fn child(record: Arc<TaskRecord>, parent: usize) -> Arc<TaskRecord> {
    edited(record, |record| record.parent_start = Some(parent))
}

fn tagged(record: Arc<TaskRecord>, tags: &[&str]) -> Arc<TaskRecord> {
    edited(record, |record| {
        record.tags = tags.iter().map(|tag| tag.to_string()).collect();
    })
}

fn urgent(record: Arc<TaskRecord>) -> Arc<TaskRecord> {
    edited(record, |record| record.priority = Some(4))
}

#[test]
fn today_puts_overdue_before_due_today() {
    let records = [
        due(task("a.md", 0, "later"), "2026-08-20"),
        due(task("a.md", 5, "now"), "2026-08-19"),
        urgent(due(task("b.md", 0, "now first"), "2026-08-19")),
        due(task("a.md", 9, "late"), "2026-08-18"),
        closed(task("a.md", 20, "finished"), Some("2026-08-19")),
        closed(task("a.md", 30, "finished before"), Some("2026-08-18")),
    ];
    assert_eq!(
        outline(&today_rows(&records, today(), true)),
        [
            "add:2026-08-19",
            "# section:overdue 1",
            "late",
            "# section:today 2",
            "now first",
            "now",
            "footer:completed",
            "finished"
        ]
    );
    let empty = today_rows(&records[4..], today(), false);
    assert_eq!(
        outline(&empty),
        ["add:2026-08-19", "empty:today", "footer:completed"]
    );
}

#[test]
fn upcoming_lists_each_day_then_each_later_month() {
    let records = [
        due(task("a.md", 0, "late"), "2026-08-01"),
        due(task("a.md", 1, "tomorrow"), "2026-08-20"),
        due(task("a.md", 2, "end of month"), "2026-08-31"),
        due(task("a.md", 3, "october"), "2026-10-02"),
        task("a.md", 4, "no date"),
    ];
    let upcoming = upcoming_rows(&records, today(), day("2026-08-20"));
    assert_eq!(
        outline(&upcoming.rows),
        [
            "# section:overdue 1",
            "late",
            "# section:day:2026-08-19",
            "add:2026-08-19",
            "# section:day:2026-08-20",
            "tomorrow",
            "add:2026-08-20",
            "# section:month:2026-08-01 1",
            "end of month",
            "# section:month:2026-10-01 1",
            "october",
        ]
    );
    assert_eq!(upcoming.day_rows[&day("2026-08-20")], 4);
}

#[test]
fn done_tasks_are_split_by_the_day_they_closed() {
    let records = [
        closed(task("a.md", 0, "undated"), None),
        closed(task("a.md", 1, "monday"), Some("2026-08-17")),
        closed(task("a.md", 2, "yesterday"), Some("2026-08-18")),
        closed(task("a.md", 3, "last week"), Some("2026-08-14")),
        closed(task("a.md", 4, "today"), Some("2026-08-19")),
    ];
    assert_eq!(
        outline(&done_rows(&records, today(), Weekday::Mon)),
        [
            "# section:done:today 1",
            "today",
            "# section:done:yesterday 1",
            "yesterday",
            "# section:done:thisWeek 1",
            "monday",
            "# section:done:earlier 2",
            "last week",
            "undated",
        ]
    );
    assert_eq!(
        outline(&done_rows(&[], today(), Weekday::Sun)),
        ["empty:done"]
    );
}

#[test]
fn subtasks_nest_under_their_parent_when_shown() {
    let records = [
        child(task("a.md", 20, "grandchild"), 10),
        task("b.md", 0, "other"),
        child(task("a.md", 10, "child"), 0),
        task("a.md", 0, "parent"),
    ];
    let mut display = TaskDisplay {
        show_subtasks: true,
        ..Default::default()
    };
    assert_eq!(
        outline(&all_rows(&records, &display, false, today())),
        [
            "# section:note:a.md 3",
            "parent",
            "  child",
            "    grandchild",
            "# section:note:b.md 1",
            "other"
        ]
    );
    display.show_subtasks = false;
    display.group_by = TaskGroupBy::None;
    assert_eq!(
        outline(&all_rows(&records, &display, false, today())),
        ["parent", "other"]
    );
    assert_eq!(
        outline(&all_rows(&[], &display, true, today())),
        ["empty:filtered"]
    );
}

#[test]
fn groups_follow_their_own_order() {
    let records = [
        tagged(task("a.md", 0, "none"), &[]),
        tagged(urgent(task("a.md", 1, "both")), &["b", "a"]),
        tagged(due(task("a.md", 2, "one"), "2026-08-22"), &["b"]),
    ];
    let sections = |group_by| -> Vec<String> {
        let display = TaskDisplay {
            group_by,
            ..Default::default()
        };
        outline(&all_rows(&records, &display, false, today()))
            .into_iter()
            .filter(|line| line.starts_with('#'))
            .collect()
    };
    assert_eq!(
        sections(TaskGroupBy::Tag),
        ["# section:tag:a 1", "# section:tag:b 2", "# section:tag: 1"]
    );
    assert_eq!(
        sections(TaskGroupBy::Priority),
        ["# section:priority:urgent 1", "# section:priority:none 2"]
    );
    assert_eq!(
        sections(TaskGroupBy::Due),
        ["# section:due:week 1", "# section:due:none 2"]
    );
}

#[test]
fn the_board_hides_cancelled_tasks_and_subtasks() {
    let records = [
        task("a.md", 0, "10 plans"),
        task("a.md", 1, "9 **plans**"),
        child(task("a.md", 2, "child"), 0),
        closed(task("a.md", 3, "done"), None),
        edited(task("a.md", 4, "dropped"), |record| {
            record.status_kind = TaskStatusKind::Cancelled;
        }),
    ];
    let lanes: Vec<Vec<String>> = task_board_lanes(&records, TaskOrderBy::Title)
        .into_iter()
        .map(|lane| {
            lane.records
                .iter()
                .map(|record| record.title.clone())
                .collect()
        })
        .collect();
    assert_eq!(
        lanes,
        [
            vec!["9 **plans**".to_string(), "10 plans".to_string()],
            vec![],
            vec!["done".to_string()]
        ]
    );
}

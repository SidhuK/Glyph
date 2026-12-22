use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::NaiveDate;

use super::rows::{items, overdue_section, section, DueBucket, EmptyTasks, SectionLabel, TaskRow};
use crate::dates::month_grid::start_of_month;
use crate::dates::{iso_date, parse_iso_date};
use crate::tasks::display::TaskOrderBy;
use crate::tasks::sort::{sort_by_due_then_priority, sort_tasks};
use crate::tasks::{TaskRecord, TaskStatusKind};

const WEEK_DAYS: i64 = 7;

pub fn due_bucket(due: Option<&str>, today: NaiveDate) -> DueBucket {
    let Some(due) = due.and_then(parse_iso_date) else {
        return DueBucket::None;
    };
    match (due - today).num_days() {
        ..0 => DueBucket::Overdue,
        0 => DueBucket::Today,
        1 => DueBucket::Tomorrow,
        2..WEEK_DAYS => DueBucket::Week,
        _ => DueBucket::Later,
    }
}

type Dated = BTreeMap<NaiveDate, Vec<Arc<TaskRecord>>>;

fn open_by_due_day(records: &[Arc<TaskRecord>]) -> Dated {
    let mut days = Dated::new();
    for record in records.iter().filter(|record| record.is_open()) {
        if let Some(due) = record.due.as_deref().and_then(parse_iso_date) {
            days.entry(due).or_default().push(record.clone());
        }
    }
    days
}

fn overdue(days: &Dated, today: NaiveDate) -> Vec<Arc<TaskRecord>> {
    let mut records: Vec<_> = days
        .range(..today)
        .flat_map(|(_, records)| records.iter().cloned())
        .collect();
    sort_tasks(&mut records, TaskOrderBy::Due);
    records
}

fn push_overdue(rows: &mut Vec<TaskRow>, days: &Dated, today: NaiveDate) {
    let overdue = overdue(days, today);
    if !overdue.is_empty() {
        rows.push(overdue_section(&overdue));
        rows.extend(items(&overdue, "overdue", true));
    }
}

fn due_on(days: &Dated, day: NaiveDate) -> Vec<Arc<TaskRecord>> {
    let mut records = days.get(&day).cloned().unwrap_or_default();
    sort_tasks(&mut records, TaskOrderBy::Priority);
    records
}

pub fn today_rows(
    records: &[Arc<TaskRecord>],
    today: NaiveDate,
    completed_expanded: bool,
) -> Vec<TaskRow> {
    let days = open_by_due_day(records);
    let today_iso = iso_date(today);
    let completed: Vec<Arc<TaskRecord>> = records
        .iter()
        .filter(|record| {
            record.status_kind == TaskStatusKind::Done
                && record.completion.as_deref() == Some(today_iso.as_str())
        })
        .cloned()
        .collect();
    let mut rows = vec![TaskRow::Add { due: today }];
    push_overdue(&mut rows, &days, today);
    let due_today = due_on(&days, today);
    if !due_today.is_empty() {
        rows.push(section("today", SectionLabel::Today, Some(due_today.len())));
        rows.extend(items(&due_today, "today", false));
    }
    if rows.len() == 1 {
        rows.push(TaskRow::Empty(EmptyTasks::Today));
    }
    if !completed.is_empty() {
        rows.push(TaskRow::CompletedFooter {
            count: completed.len(),
            is_expanded: completed_expanded,
        });
        if completed_expanded {
            rows.extend(items(&completed, "completed", false));
        }
    }
    rows
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct UpcomingRows {
    pub rows: Vec<TaskRow>,
    pub day_rows: BTreeMap<NaiveDate, usize>,
}

pub fn upcoming_rows(
    records: &[Arc<TaskRecord>],
    today: NaiveDate,
    last_day: NaiveDate,
) -> UpcomingRows {
    let last_day = last_day.max(today);
    let days = open_by_due_day(records);
    let mut upcoming = UpcomingRows::default();
    push_overdue(&mut upcoming.rows, &days, today);
    for day in today.iter_days().take_while(|day| *day <= last_day) {
        let id = format!("day:{day}");
        upcoming.day_rows.insert(day, upcoming.rows.len());
        upcoming
            .rows
            .push(section(&id, SectionLabel::Day(day), None));
        upcoming.rows.extend(items(&due_on(&days, day), &id, false));
        upcoming.rows.push(TaskRow::Add { due: day });
    }
    let mut months = Dated::new();
    for (day, records) in days
        .range(last_day..)
        .skip_while(|(day, _)| **day == last_day)
    {
        months
            .entry(start_of_month(*day))
            .or_default()
            .extend(records.iter().cloned());
    }
    for (month, mut records) in months {
        let id = format!("month:{month}");
        let label = SectionLabel::Month(month);
        sort_by_due_then_priority(&mut records);
        upcoming.rows.push(section(&id, label, Some(records.len())));
        upcoming.rows.extend(items(&records, &id, true));
    }
    upcoming
}

use std::cmp::Ordering;
use std::sync::Arc;

use chrono::{NaiveDate, Weekday};

use super::rows::{items, section, DoneBucket, EmptyTasks, SectionLabel, TaskRow};
use crate::dates::month_grid::{add_days, start_of_week};
use crate::dates::parse_iso_date;
use crate::tasks::sort::compare_note_order;
use crate::tasks::TaskRecord;

fn closed_day(record: &TaskRecord) -> Option<NaiveDate> {
    let day = record.completion.as_deref().or(record.cancelled.as_deref());
    day.and_then(parse_iso_date)
}

fn compare_closed(left: &TaskRecord, right: &TaskRecord) -> Ordering {
    let (left_day, right_day) = (closed_day(left), closed_day(right));
    let by_note_update = match left_day {
        None => right.note_updated_ms.cmp(&left.note_updated_ms),
        Some(_) => Ordering::Equal,
    };
    right_day
        .cmp(&left_day)
        .then(by_note_update)
        .then_with(|| compare_note_order(left, right))
}

pub fn done_rows(
    records: &[Arc<TaskRecord>],
    today: NaiveDate,
    week_start: Weekday,
) -> Vec<TaskRow> {
    let first_of_week = start_of_week(today, week_start);
    let bucket_of = |record: &TaskRecord| match closed_day(record) {
        Some(day) if day == today => DoneBucket::Today,
        Some(day) if day == add_days(today, -1) => DoneBucket::Yesterday,
        Some(day) if day >= first_of_week && day < today => DoneBucket::ThisWeek,
        _ => DoneBucket::Earlier,
    };
    let mut rows = Vec::new();
    for bucket in DoneBucket::ALL {
        let mut members: Vec<Arc<TaskRecord>> = records
            .iter()
            .filter(|record| bucket_of(record) == *bucket)
            .cloned()
            .collect();
        if members.is_empty() {
            continue;
        }
        members.sort_by(|left, right| compare_closed(left, right));
        let label = SectionLabel::Done(*bucket);
        rows.push(section(
            &format!("done:{bucket}"),
            label,
            Some(members.len()),
        ));
        rows.extend(items(&members, bucket.as_str(), false));
    }
    if rows.is_empty() {
        rows.push(TaskRow::Empty(EmptyTasks::Done));
    }
    rows
}

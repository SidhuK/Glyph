use chrono::NaiveDate;
use glyph_core::{
    dates::parse_iso_date,
    note_properties::tags::tag_label,
    rel_path::display_name_from_path,
    tasks::filters::{TaskFilterKind, TaskFilters},
};
use gpui::{App, SharedString};

use crate::{
    t,
    tasks::widgets::{compact_date, priority_label, status_label},
};

pub fn priority_filter_label(priority: u8) -> SharedString {
    match priority {
        0 => t!("tasks.priority.lowest"),
        priority => priority_label(Some(priority)),
    }
}

fn list_summary(labels: Vec<SharedString>) -> Option<SharedString> {
    let count = labels.len();
    let first = labels.into_iter().next()?;
    match count {
        1 => Some(first),
        _ => Some(t!(
            "tasks.filters.andMore",
            first = first,
            count = count - 1
        )),
    }
}

pub fn filter_summary(
    kind: TaskFilterKind,
    filters: &TaskFilters,
    today: NaiveDate,
    cx: &App,
) -> Option<SharedString> {
    let date = |date: &Option<String>| {
        let date = date.as_deref()?;
        match parse_iso_date(date) {
            Some(date) => Some(compact_date(date, today, cx).into()),
            None => Some(date.to_owned().into()),
        }
    };
    let list = |values: &[String], label: fn(&str) -> String| {
        list_summary(values.iter().map(|value| label(value).into()).collect())
    };
    match kind {
        TaskFilterKind::Note => list(&filters.note_paths, |path| {
            display_name_from_path(path).to_owned()
        }),
        TaskFilterKind::Folder => list(&filters.folder_prefixes, str::to_owned),
        TaskFilterKind::Tag => list(&filters.tags, tag_label),
        TaskFilterKind::Status => {
            let statuses = filters.statuses.iter();
            list_summary(statuses.map(|status| status_label(*status)).collect())
        }
        TaskFilterKind::Priority => {
            let priorities = filters.priorities.iter();
            let none = filters
                .include_no_priority
                .then(|| t!("tasks.priority.none"));
            list_summary(
                priorities
                    .map(|priority| priority_filter_label(*priority))
                    .chain(none)
                    .collect(),
            )
        }
        TaskFilterKind::DueBefore => date(&filters.due_before),
        TaskFilterKind::DueAfter => date(&filters.due_after),
        TaskFilterKind::DueNone => None,
    }
}

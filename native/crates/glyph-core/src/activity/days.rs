use std::cmp::Reverse;
use std::collections::BTreeMap;

use chrono::NaiveDate;
use indexmap::IndexMap;

use crate::dates::{parse_timestamp, periods::daily_note_date_from_path};
use crate::index::types::NoteActivityItem;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayNote {
    pub note_path: String,
    pub updated_ms: i64,
    pub is_daily: bool,
    pub is_created: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActivityDay {
    pub notes: IndexMap<String, DayNote>,
}

pub type ActivityDays = BTreeMap<NaiveDate, ActivityDay>;

impl ActivityDay {
    pub fn sorted_notes(&self) -> Vec<&DayNote> {
        let mut notes: Vec<&DayNote> = self.notes.values().collect();
        notes.sort_by_key(|note| (!note.is_daily, Reverse(note.updated_ms)));
        notes
    }
}

pub fn activity_days<'a>(
    notes: impl IntoIterator<Item = &'a NoteActivityItem>,
    daily_notes_folder: Option<&str>,
) -> ActivityDays {
    let mut days = ActivityDays::new();
    for note in notes {
        let daily_date = daily_notes_folder
            .and_then(|folder| daily_note_date_from_path(&note.note_path, folder));
        let created = parse_timestamp(&note.created);
        let updated = parse_timestamp(&note.updated);
        let updated_ms = updated.map_or(0, |time| time.timestamp_millis());
        for (time, is_created) in [(created, true), (updated, false)] {
            let Some(date) = time.map(|time| time.date_naive()) else {
                continue;
            };
            let day_note = days
                .entry(date)
                .or_default()
                .notes
                .entry(note.note_path.clone())
                .or_insert_with(|| DayNote {
                    note_path: note.note_path.clone(),
                    updated_ms,
                    is_daily: daily_date == Some(date),
                    is_created: false,
                });
            day_note.is_created |= is_created;
        }
    }
    days
}

#[cfg(test)]
pub(super) fn activity_item(path: &str, created: &str, updated: &str) -> NoteActivityItem {
    NoteActivityItem {
        note_path: path.to_string(),
        created: format!("{created}T12:00:00"),
        updated: format!("{updated}T12:00:00"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dates::parse_iso_date;

    #[test]
    fn groups_notes_by_created_and_edited_day() {
        let notes = [
            activity_item("a.md", "2026-08-01", "2026-08-03"),
            activity_item("Daily/2026-08-03.md", "2026-08-03", "2026-08-03"),
        ];
        let days = activity_days(&notes, Some("Daily"));
        assert_eq!(days.len(), 2);
        let first = &days[&parse_iso_date("2026-08-01").unwrap()];
        assert!(first.notes["a.md"].is_created);
        let third = &days[&parse_iso_date("2026-08-03").unwrap()];
        let paths: Vec<&str> = third
            .sorted_notes()
            .iter()
            .map(|note| note.note_path.as_str())
            .collect();
        assert_eq!(paths, ["Daily/2026-08-03.md", "a.md"]);
        assert!(!third.notes["a.md"].is_created);
        assert!(third.notes["Daily/2026-08-03.md"].is_daily);
    }
}

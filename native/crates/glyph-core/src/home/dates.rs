use chrono::{DateTime, Datelike, Local, NaiveDate};

use crate::dates::localized::{format_localized, DateStyle};
use crate::dates::{format_date, parse_iso_date, DateDisplayFormat};
use crate::language::AppLanguage;
use crate::rel_path::{basename, display_name_from_path, is_excalidraw_path, is_markdown_path};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HomeNoteAge {
    Unknown,
    JustNow,
    Minutes(i64),
    Hours(i64),
    Yesterday,
    Date(String),
}

fn full_date(date: NaiveDate, format: DateDisplayFormat, language: AppLanguage) -> String {
    match format {
        DateDisplayFormat::Friendly => format_localized(date, language, DateStyle::MonthDayYear),
        format => format_date(date, format),
    }
}

pub fn home_note_title(
    path: &str,
    today: NaiveDate,
    format: DateDisplayFormat,
    language: AppLanguage,
) -> String {
    let name = display_name_from_path(path);
    if !is_markdown_path(path) {
        let title = if is_excalidraw_path(path) {
            name
        } else {
            basename(path)
        };
        return title.to_string();
    }
    match parse_iso_date(name) {
        None => name.to_string(),
        Some(day) if day.year() == today.year() => {
            format_localized(day, language, DateStyle::LongWeekdayMonthDay)
        }
        Some(day) => full_date(day, format, language),
    }
}

pub fn home_note_age(
    updated: Option<DateTime<Local>>,
    now: DateTime<Local>,
    format: DateDisplayFormat,
    language: AppLanguage,
) -> HomeNoteAge {
    let Some(updated) = updated else {
        return HomeNoteAge::Unknown;
    };
    let minutes = (now - updated).num_minutes();
    match minutes {
        ..1 => return HomeNoteAge::JustNow,
        1..60 => return HomeNoteAge::Minutes(minutes),
        _ => {}
    }
    let (day, today) = (updated.date_naive(), now.date_naive());
    match (today - day).num_days() {
        0 => HomeNoteAge::Hours(minutes / 60),
        1 => HomeNoteAge::Yesterday,
        2..7 => HomeNoteAge::Date(format_localized(day, language, DateStyle::LongWeekday)),
        _ if day.year() == today.year() => {
            HomeNoteAge::Date(format_localized(day, language, DateStyle::MonthDay))
        }
        _ => HomeNoteAge::Date(full_date(day, format, language)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dates::parse_timestamp;

    #[test]
    fn daily_notes_are_titled_by_their_day() {
        let today = parse_iso_date("2026-08-21").unwrap();
        let title =
            |path| home_note_title(path, today, DateDisplayFormat::Friendly, AppLanguage::En);
        assert_eq!(title("Daily/2026-08-20.md"), "Thursday, August 20");
        assert_eq!(title("Daily/2025-08-20.md"), "Aug 20, 2025");
        assert_eq!(title("Work/Plan.md"), "Plan");
        assert_eq!(title("Work/data.csv"), "data.csv");
    }

    #[test]
    fn ages_grow_from_minutes_to_dates() {
        let now = parse_timestamp("2026-08-21T12:00:00").unwrap();
        let age = |updated: &str| {
            let updated = parse_timestamp(updated);
            home_note_age(updated, now, DateDisplayFormat::Friendly, AppLanguage::En)
        };
        assert_eq!(age(""), HomeNoteAge::Unknown);
        assert_eq!(age("2026-08-21T11:59:30"), HomeNoteAge::JustNow);
        assert_eq!(age("2026-08-21T11:20:00"), HomeNoteAge::Minutes(40));
        assert_eq!(age("2026-08-21T08:30:00"), HomeNoteAge::Hours(3));
        assert_eq!(age("2026-08-20T23:30:00"), HomeNoteAge::Yesterday);
        assert_eq!(
            age("2026-08-18T12:00:00"),
            HomeNoteAge::Date("Tuesday".into())
        );
        assert_eq!(
            age("2026-08-01T12:00:00"),
            HomeNoteAge::Date("Aug 1".into())
        );
    }
}

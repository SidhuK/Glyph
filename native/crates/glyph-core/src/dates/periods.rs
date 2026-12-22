use chrono::{Datelike, Days, NaiveDate, Weekday};

use super::{iso_date, parse_iso_date};
use crate::string_enum::string_enum;

string_enum! {
    pub enum PeriodKind {
        Day => "day",
        Week => "week",
        Month => "month",
        Quarter => "quarter",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Period {
    Day(NaiveDate),
    Week { iso_year: i32, week: u32 },
    Month { year: i32, month: u32 },
    Quarter { year: i32, quarter: u32 },
}

impl Period {
    pub fn containing(kind: PeriodKind, date: NaiveDate) -> Self {
        match kind {
            PeriodKind::Day => Self::Day(date),
            PeriodKind::Week => Self::Week {
                iso_year: date.iso_week().year(),
                week: date.iso_week().week(),
            },
            PeriodKind::Month => Self::Month {
                year: date.year(),
                month: date.month(),
            },
            PeriodKind::Quarter => Self::Quarter {
                year: date.year(),
                quarter: quarter_of(date),
            },
        }
    }

    pub fn kind(self) -> PeriodKind {
        match self {
            Self::Day(_) => PeriodKind::Day,
            Self::Week { .. } => PeriodKind::Week,
            Self::Month { .. } => PeriodKind::Month,
            Self::Quarter { .. } => PeriodKind::Quarter,
        }
    }

    pub fn stem(self) -> String {
        match self {
            Self::Day(date) => iso_date(date),
            Self::Week { iso_year, week } => format!("{iso_year}-W{week:02}"),
            Self::Month { year, month } => format!("{year}-{month:02}"),
            Self::Quarter { year, quarter } => format!("{year}-Q{quarter}"),
        }
    }

    pub fn anchor_date(self) -> Option<NaiveDate> {
        match self {
            Self::Day(date) => Some(date),
            Self::Week { iso_year, week } => {
                NaiveDate::from_isoywd_opt(iso_year, week, Weekday::Mon)
            }
            Self::Month { year, month } => NaiveDate::from_ymd_opt(year, month, 1),
            Self::Quarter { year, quarter } => {
                NaiveDate::from_ymd_opt(year, quarter.checked_sub(1)? * 3 + 1, 1)
            }
        }
    }

    pub fn note_path(self, folder: &str) -> Result<String, String> {
        dated_note_path(folder, &format!("{}.md", self.stem()))
    }

    pub fn default_content(self) -> String {
        format!("# {}\n", self.stem())
    }
}

pub fn quarter_of(date: NaiveDate) -> u32 {
    date.month0() / 3 + 1
}

fn is_absolute(path: &str) -> bool {
    let bytes = path.as_bytes();
    path.starts_with('/')
        || (bytes.len() > 2
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && matches!(bytes[2], b'/' | b'\\'))
}

fn dated_note_path(folder: &str, file_name: &str) -> Result<String, String> {
    if is_absolute(folder) || folder.starts_with('\\') {
        return Err(format!(
            "Dated note folder must be a relative path, got: {folder}"
        ));
    }
    let normalized = folder.replace('\\', "/");
    let normalized = normalized.trim_end_matches('/');
    if normalized.split('/').any(|segment| segment == "..") {
        return Err(format!(
            "Dated note folder cannot include parent traversal segments: {folder}"
        ));
    }
    if normalized.is_empty() {
        return Ok(file_name.to_string());
    }
    Ok(format!("{normalized}/{file_name}"))
}

pub fn daily_note_date_from_path(path: &str, folder: &str) -> Option<NaiveDate> {
    let path = path.replace('\\', "/");
    let folder = folder.replace('\\', "/");
    let folder = folder.trim_matches('/');
    let file_name = if folder.is_empty() {
        path.as_str()
    } else {
        path.strip_prefix(folder)?.strip_prefix('/')?
    };
    parse_iso_date(file_name.strip_suffix(".md")?)
}

pub fn next_date(date: NaiveDate) -> Option<NaiveDate> {
    date.checked_add_days(Days::new(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(text: &str) -> NaiveDate {
        parse_iso_date(text).unwrap()
    }

    #[test]
    fn names_every_kind_of_period() {
        let day = date("2027-01-01");
        let stems: Vec<String> = PeriodKind::ALL
            .iter()
            .map(|kind| Period::containing(*kind, day).stem())
            .collect();
        assert_eq!(stems, ["2027-01-01", "2026-W53", "2027-01", "2027-Q1"]);
    }

    #[test]
    fn anchors_periods_on_their_first_day() {
        let day = date("2026-08-23");
        let anchor = |kind| Period::containing(kind, day).anchor_date().unwrap();
        assert_eq!(anchor(PeriodKind::Week), date("2026-08-17"));
        assert_eq!(anchor(PeriodKind::Month), date("2026-08-01"));
        assert_eq!(anchor(PeriodKind::Quarter), date("2026-07-01"));
    }

    #[test]
    fn builds_paths_inside_the_space_only() {
        let period = Period::Day(date("2026-08-23"));
        assert_eq!(period.note_path("Daily/").unwrap(), "Daily/2026-08-23.md");
        assert_eq!(period.note_path("").unwrap(), "2026-08-23.md");
        assert!(period.note_path("/etc").is_err());
        assert!(period.note_path("C:\\Notes").is_err());
        assert!(period.note_path("Daily/../..").is_err());
    }

    #[test]
    fn recognizes_daily_notes() {
        let found = daily_note_date_from_path("Daily/2026-08-23.md", "Daily");
        assert_eq!(found, Some(date("2026-08-23")));
        assert_eq!(
            daily_note_date_from_path("Daily/Old/2026-08-23.md", "Daily"),
            None
        );
        assert_eq!(daily_note_date_from_path("Daily/Plan.md", "Daily"), None);
        assert_eq!(next_date(date("2026-12-31")), Some(date("2027-01-01")));
    }
}

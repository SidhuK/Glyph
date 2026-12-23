use chrono::{DateTime, Datelike as _, Local, NaiveDate, TimeZone as _};
use glyph_core::dates::{DateDisplayFormat, format_clock_12h, format_date as display_date, today};

use crate::{
    i18n::{DateStyle, format_date, relative_time},
    t,
};

pub struct SavedAt(DateTime<Local>);

fn day_label(date: NaiveDate, today: NaiveDate) -> String {
    match (today - date).num_days() {
        0 => t!("editor:infoSidebar.history.today").to_string(),
        1 => t!("editor:infoSidebar.history.yesterday").to_string(),
        _ if date.year() == today.year() => format_date(date, DateStyle::WeekdayShortDay),
        _ => format_date(date, DateStyle::WeekdayShortDayYear),
    }
}

impl SavedAt {
    pub fn of(timestamp_ms: i64) -> Option<Self> {
        Local.timestamp_millis_opt(timestamp_ms).single().map(Self)
    }

    pub fn day(&self) -> String {
        day_label(self.0.date_naive(), today())
    }

    pub fn time(&self) -> String {
        format_clock_12h(self.0)
    }

    pub fn day_and_time(&self) -> String {
        format!("{}, {}", self.day(), self.time())
    }

    pub fn full(&self, format: DateDisplayFormat) -> String {
        format!(
            "{}, {}",
            display_date(self.0.date_naive(), format),
            self.time()
        )
    }

    pub fn relative(&self) -> String {
        relative_time((Local::now() - self.0).num_milliseconds())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_named_by_their_distance() {
        let day = |year, month, day| NaiveDate::from_ymd_opt(year, month, day).unwrap();
        let today = day(2026, 1, 2);
        assert_eq!(day_label(today, today), "Today");
        assert_eq!(day_label(day(2026, 1, 1), today), "Yesterday");
        assert_eq!(day_label(day(2025, 12, 31), today), "Wed, Dec 31, 2025");
        assert_eq!(day_label(day(2026, 1, 9), today), "Fri, Jan 9");
    }
}

use chrono::{Datelike, NaiveDate};
use indexmap::IndexSet;

use super::days::ActivityDays;
use crate::dates::localized::{format_localized, format_localized_range, DateStyle};
use crate::dates::month_grid::{end_of_month, start_of_month};
use crate::language::AppLanguage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DaySpan {
    pub from: NaiveDate,
    pub to: NaiveDate,
}

impl DaySpan {
    pub fn between(left: NaiveDate, right: NaiveDate) -> Self {
        Self {
            from: left.min(right),
            to: left.max(right),
        }
    }

    pub fn month_of(date: NaiveDate) -> Self {
        Self {
            from: start_of_month(date),
            to: end_of_month(date),
        }
    }

    pub fn is_single_day(self) -> bool {
        self.from == self.to
    }

    pub fn contains(self, date: NaiveDate) -> bool {
        (self.from..=self.to).contains(&date)
    }

    pub fn note_paths(self, days: &ActivityDays) -> Vec<String> {
        let paths: IndexSet<&String> = days
            .range(self.from..=self.to)
            .flat_map(|(_, day)| day.notes.keys())
            .collect();
        paths.into_iter().cloned().collect()
    }

    pub fn label(self, today: NaiveDate, language: AppLanguage) -> String {
        let is_this_year = self.from.year() == today.year() && self.to.year() == today.year();
        let pick = |short, with_year| if is_this_year { short } else { with_year };
        if self == Self::month_of(self.from) {
            let style = pick(DateStyle::LongMonth, DateStyle::LongMonthYear);
            return format_localized(self.from, language, style);
        }
        if self.is_single_day() {
            let style = pick(DateStyle::LongWeekdayMonthDay, DateStyle::Full);
            return format_localized(self.from, language, style);
        }
        let style = pick(DateStyle::LongMonthDay, DateStyle::LongMonthDayYear);
        format_localized_range(self.from, self.to, language, style)
    }
}

#[cfg(test)]
mod tests {
    use super::super::days::{activity_days, activity_item};
    use super::*;
    use crate::dates::parse_iso_date;

    fn day(text: &str) -> NaiveDate {
        parse_iso_date(text).unwrap()
    }

    #[test]
    fn labels_name_the_shortest_clear_period() {
        let today = day("2026-08-21");
        let label = |from: &str, to: &str| {
            DaySpan::between(day(from), day(to))
                .label(today, AppLanguage::En)
                .replace('\u{2009}', " ")
        };
        assert_eq!(label("2026-08-31", "2026-08-01"), "August");
        assert_eq!(label("2025-08-01", "2025-08-31"), "August 2025");
        assert_eq!(label("2026-08-20", "2026-08-20"), "Thursday, August 20");
        assert_eq!(label("2026-08-20", "2026-08-22"), "August 20 – 22");
    }

    #[test]
    fn collects_each_note_in_the_span_once() {
        let notes = [
            activity_item("a.md", "2026-08-01", "2026-08-02"),
            activity_item("b.md", "2026-07-01", "2026-07-02"),
        ];
        let days = activity_days(&notes, None);
        assert_eq!(
            DaySpan::month_of(day("2026-08-15")).note_paths(&days),
            ["a.md"]
        );
    }
}

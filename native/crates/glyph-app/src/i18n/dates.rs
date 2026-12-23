use std::{collections::HashMap, sync::LazyLock};

use chrono::{Datelike as _, NaiveDate, Weekday};
use serde::Deserialize;

use super::{Language, current_language};
use crate::assets::embedded;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DateStyle {
    MonthYear,
    Year,
    Weekday,
    WeekdayShort,
    WeekdayNarrow,
    WeekdayShortDay,
    WeekdayShortDayYear,
    WeekdayLongDay,
    MonthDay,
    Medium,
    Full,
}

#[derive(Deserialize)]
struct DatePattern {
    template: String,
    months: Vec<String>,
    weekdays: Vec<String>,
}

type DatePatterns = HashMap<String, HashMap<DateStyle, DatePattern>>;

static PATTERNS: LazyLock<DatePatterns> = LazyLock::new(|| {
    let bytes = embedded("date-formats.json").expect("date formats are embedded");
    serde_json::from_slice(bytes).expect("date formats are valid")
});

pub fn format_date(date: NaiveDate, style: DateStyle) -> String {
    format_date_in(current_language(), date, style)
}

pub fn format_date_in(language: Language, date: NaiveDate, style: DateStyle) -> String {
    let pattern = &PATTERNS[language.id()][&style];
    let name =
        |names: &[String], index: u32| names.get(index as usize).cloned().unwrap_or_default();
    let weekday = date.weekday().num_days_from_sunday();
    pattern
        .template
        .replace("{day2}", &format!("{:02}", date.day()))
        .replace("{day}", &date.day().to_string())
        .replace("{year}", &date.year().to_string())
        .replace("{month}", &name(&pattern.months, date.month0()))
        .replace("{weekday}", &name(&pattern.weekdays, weekday))
}

pub fn first_weekday(language: Language) -> Weekday {
    match language {
        Language::German | Language::Spanish | Language::French | Language::Polish => Weekday::Mon,
        Language::English
        | Language::Japanese
        | Language::Korean
        | Language::BrazilianPortuguese => Weekday::Sun,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_match_the_web_formats() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 2).unwrap();
        let cases = [
            (Language::English, DateStyle::MonthYear, "December 2026"),
            (Language::English, DateStyle::WeekdayShortDay, "Wed, Dec 2"),
            (
                Language::English,
                DateStyle::WeekdayShortDayYear,
                "Wed, Dec 2, 2026",
            ),
            (Language::Polish, DateStyle::MonthYear, "grudzień 2026"),
            (
                Language::Polish,
                DateStyle::WeekdayLongDay,
                "środa, 2 grudnia",
            ),
            (Language::German, DateStyle::Medium, "02.12.2026"),
            (Language::Japanese, DateStyle::Full, "2026年12月2日水曜日"),
            (Language::Spanish, DateStyle::WeekdayNarrow, "X"),
        ];
        for (language, style, expected) in cases {
            assert_eq!(format_date_in(language, date, style), expected);
        }
    }
}

use std::sync::LazyLock;

use chrono::{Datelike, Days, NaiveDate, Weekday};
use regex::Regex;

use crate::dates::month_grid::start_of_week;
use crate::dates::parse_iso_date;

static MONTH_FIRST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([a-z]+)\.? (\d{1,2})(?:st|nd|rd|th)?$").expect("month pattern is valid")
});
static DAY_FIRST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\d{1,2})(?:st|nd|rd|th)? ([a-z]+)\.?$").expect("day pattern is valid")
});

const MONTH_NAMES: [&[&str]; 12] = [
    &["january", "jan"],
    &["february", "feb"],
    &["march", "mar"],
    &["april", "apr"],
    &["may"],
    &["june", "jun"],
    &["july", "jul"],
    &["august", "aug"],
    &["september", "sep", "sept"],
    &["october", "oct"],
    &["november", "nov"],
    &["december", "dec"],
];

fn weekday(word: &str) -> Option<Weekday> {
    Some(match word {
        "monday" | "mon" => Weekday::Mon,
        "tuesday" | "tue" | "tues" => Weekday::Tue,
        "wednesday" | "wed" => Weekday::Wed,
        "thursday" | "thu" | "thur" | "thurs" => Weekday::Thu,
        "friday" | "fri" => Weekday::Fri,
        "saturday" | "sat" => Weekday::Sat,
        "sunday" | "sun" => Weekday::Sun,
        _ => return None,
    })
}

fn next_weekday(today: NaiveDate, weekday: Weekday) -> NaiveDate {
    let distance = weekday.days_since(today.weekday());
    today + Days::new(if distance == 0 { 7 } else { distance.into() })
}

fn weekday_of_next_week(today: NaiveDate, weekday: Weekday) -> NaiveDate {
    let next_week = start_of_week(today, Weekday::Mon) + Days::new(7);
    next_week + Days::new(weekday.num_days_from_monday().into())
}

fn relative_date(text: &str, today: NaiveDate) -> Option<NaiveDate> {
    match text {
        "today" => return Some(today),
        "tomorrow" => return Some(today + Days::new(1)),
        "next week" => return Some(weekday_of_next_week(today, Weekday::Mon)),
        _ => {}
    }
    if let Some(weekday) = weekday(text) {
        return Some(next_weekday(today, weekday));
    }
    let word = text.strip_prefix("next ")?;
    weekday(word.strip_suffix('.').unwrap_or(word))
        .map(|weekday| weekday_of_next_week(today, weekday))
}

fn month_day(text: &str, today: NaiveDate) -> Option<NaiveDate> {
    let (month, day) = if let Some(found) = MONTH_FIRST.captures(text) {
        (found[1].to_string(), found[2].parse().ok()?)
    } else {
        let found = DAY_FIRST.captures(text)?;
        (found[2].to_string(), found[1].parse().ok()?)
    };
    let month = MONTH_NAMES
        .iter()
        .position(|names| names.contains(&month.as_str()))? as u32
        + 1;
    NaiveDate::from_ymd_opt(today.year(), month, day)
        .filter(|date| *date >= today)
        .or_else(|| NaiveDate::from_ymd_opt(today.year() + 1, month, day))
}

pub fn parse_natural_date(input: &str, today: NaiveDate) -> Option<NaiveDate> {
    let text = input
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    parse_iso_date(&text)
        .or_else(|| relative_date(&text, today))
        .or_else(|| month_day(&text, today))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dates::iso_date;

    #[test]
    fn reads_the_ways_people_write_dates() {
        let wednesday = parse_iso_date("2026-08-19").unwrap();
        for (input, expected) in [
            ("2026-12-01", Some("2026-12-01")),
            (" Today ", Some("2026-08-19")),
            ("tomorrow", Some("2026-08-20")),
            ("wed", Some("2026-08-26")),
            ("Friday", Some("2026-08-21")),
            ("next  friday", Some("2026-08-28")),
            ("next tue.", Some("2026-08-25")),
            ("next week", Some("2026-08-24")),
            ("aug 19", Some("2026-08-19")),
            ("Aug. 18th", Some("2027-08-18")),
            ("3rd september", Some("2026-09-03")),
            ("feb 30", None),
            ("2026-02-30", None),
            ("someday", None),
            ("", None),
        ] {
            assert_eq!(
                parse_natural_date(input, wednesday)
                    .map(iso_date)
                    .as_deref(),
                expected,
                "{input}"
            );
        }
    }
}

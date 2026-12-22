use chrono::{Datelike as _, Days, NaiveDate, Weekday};

const DAYS_IN_WEEK: i64 = 7;
const WEEKDAYS: [(&[&str], Weekday); 7] = [
    (&["sunday", "sun"], Weekday::Sun),
    (&["monday", "mon"], Weekday::Mon),
    (&["tuesday", "tue", "tues"], Weekday::Tue),
    (&["wednesday", "wed"], Weekday::Wed),
    (&["thursday", "thu", "thur", "thurs"], Weekday::Thu),
    (&["friday", "fri"], Weekday::Fri),
    (&["saturday", "sat"], Weekday::Sat),
];
const MONTHS: [&[&str]; 12] = [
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
    WEEKDAYS
        .iter()
        .find(|(names, _)| names.contains(&word))
        .map(|(_, day)| *day)
}

fn month(word: &str) -> Option<u32> {
    let index = MONTHS.iter().position(|names| names.contains(&word))?;
    u32::try_from(index + 1).ok()
}

fn day_number(word: &str) -> Option<u32> {
    let digits = ["st", "nd", "rd", "th"]
        .iter()
        .find_map(|suffix| word.strip_suffix(suffix))
        .unwrap_or(word);
    let valid = (1..=2).contains(&digits.len()) && digits.bytes().all(|byte| byte.is_ascii_digit());
    valid.then(|| digits.parse().ok()).flatten()
}

fn next_weekday(today: NaiveDate, target: Weekday) -> Option<NaiveDate> {
    let today_index = i64::from(today.weekday().num_days_from_monday());
    let distance =
        (i64::from(target.num_days_from_monday()) - today_index).rem_euclid(DAYS_IN_WEEK);
    let days = if distance == 0 {
        DAYS_IN_WEEK
    } else {
        distance
    };
    today.checked_add_days(Days::new(days as u64))
}

fn weekday_of_next_week(today: NaiveDate, target: Weekday) -> Option<NaiveDate> {
    let monday = next_weekday(today, Weekday::Mon)?;
    monday.checked_add_days(Days::new(u64::from(target.num_days_from_monday())))
}

fn next_month_day(today: NaiveDate, month: u32, day: u32) -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(today.year(), month, day)
        .filter(|date| *date >= today)
        .or_else(|| NaiveDate::from_ymd_opt(today.year() + 1, month, day))
}

fn iso_date(text: &str) -> Option<NaiveDate> {
    let parts: Vec<&str> = text.split('-').collect();
    let widths: Vec<usize> = parts.iter().map(|part| part.len()).collect();
    (widths == [4, 2, 2])
        .then(|| NaiveDate::parse_from_str(text, "%Y-%m-%d").ok())
        .flatten()
}

pub fn parse_natural_date(input: &str, today: NaiveDate) -> Option<NaiveDate> {
    let text = input.to_lowercase();
    let words: Vec<&str> = text.split_whitespace().collect();
    match words.as_slice() {
        ["today"] => Some(today),
        ["tomorrow"] => today.succ_opt(),
        ["next", "week"] => weekday_of_next_week(today, Weekday::Mon),
        ["next", day] => weekday_of_next_week(today, weekday(day.trim_end_matches('.'))?),
        [word] => match weekday(word) {
            Some(day) => next_weekday(today, day),
            None => iso_date(word),
        },
        [first, second] => {
            let month_first = month(first.trim_end_matches('.')).zip(day_number(second));
            let day_first = || month(second.trim_end_matches('.')).zip(day_number(first));
            let (month, day) = month_first.or_else(day_first)?;
            next_month_day(today, month, day)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    #[test]
    fn reads_the_phrases_the_web_app_reads() {
        let today = date(2026, 7, 29);
        let cases = [
            ("Tomorrow", Some(date(2026, 7, 30))),
            ("wed", Some(date(2026, 8, 5))),
            ("next week", Some(date(2026, 8, 3))),
            ("next fri", Some(date(2026, 8, 7))),
            ("jul 4th", Some(date(2027, 7, 4))),
            ("30 july", Some(date(2026, 7, 30))),
            ("2026-02-30", None),
            ("2026-12-01", Some(date(2026, 12, 1))),
            ("someday", None),
        ];
        for (input, expected) in cases {
            assert_eq!(parse_natural_date(input, today), expected, "{input}");
        }
    }
}

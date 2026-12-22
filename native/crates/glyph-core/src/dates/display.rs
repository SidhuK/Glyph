use chrono::{DateTime, Datelike, Local, NaiveDate, NaiveDateTime, TimeZone, Timelike, Utc};

use crate::string_enum::string_enum;

string_enum! {
    pub enum DateDisplayFormat {
        Us => "us",
        European => "european",
        Friendly => "friendly",
        Iso => "iso",
    } default Friendly
}

impl DateDisplayFormat {
    pub fn option_label(self) -> &'static str {
        match self {
            Self::Us => "US — 08/23/2026",
            Self::European => "European — 23/08/2026",
            Self::Friendly => "Friendly — August 23, 2026",
            Self::Iso => "ISO — 2026-08-23",
        }
    }
}

pub fn parse_iso_date(text: &str) -> Option<NaiveDate> {
    let bytes = text.as_bytes();
    let has_shape = bytes.len() == 10
        && bytes.iter().enumerate().all(|(index, byte)| match index {
            4 | 7 => *byte == b'-',
            _ => byte.is_ascii_digit(),
        });
    if !has_shape {
        return None;
    }
    NaiveDate::from_ymd_opt(
        text[..4].parse().ok()?,
        text[5..7].parse().ok()?,
        text[8..].parse().ok()?,
    )
}

pub fn iso_date(date: NaiveDate) -> String {
    format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day())
}

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

pub fn today_iso() -> String {
    iso_date(today())
}

pub fn parse_timestamp(text: &str) -> Option<DateTime<Local>> {
    let trimmed = text.trim();
    if let Ok(instant) = DateTime::parse_from_rfc3339(trimmed) {
        return Some(instant.with_timezone(&Local));
    }
    if let Ok(instant) = DateTime::parse_from_rfc2822(trimmed) {
        return Some(instant.with_timezone(&Local));
    }
    const LOCAL_FORMATS: [&str; 4] = [
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%dT%H:%M",
        "%Y-%m-%d %H:%M",
    ];
    LOCAL_FORMATS
        .iter()
        .find_map(|format| NaiveDateTime::parse_from_str(trimmed, format).ok())
        .and_then(|local| Local.from_local_datetime(&local).earliest())
}

pub fn parse_display_date(text: &str) -> Option<NaiveDate> {
    parse_iso_date(text.trim())
        .or_else(|| parse_timestamp(text).map(|timestamp| timestamp.date_naive()))
}

pub fn local_date_from_millis(millis: i64) -> Option<NaiveDate> {
    Some(
        Utc.timestamp_millis_opt(millis)
            .single()?
            .with_timezone(&Local)
            .date_naive(),
    )
}

pub fn format_date(date: NaiveDate, format: DateDisplayFormat) -> String {
    let (year, month, day) = (date.year(), date.month(), date.day());
    match format {
        DateDisplayFormat::Us => format!("{month:02}/{day:02}/{year}"),
        DateDisplayFormat::European => format!("{day:02}/{month:02}/{year}"),
        DateDisplayFormat::Iso => format!("{year}-{month:02}-{day:02}"),
        DateDisplayFormat::Friendly => format!("{} {day}, {year}", date.format("%B")),
    }
}

pub fn format_date_with_weekday(date: NaiveDate, format: DateDisplayFormat) -> String {
    format!("{}, {}", date.format("%A"), format_date(date, format))
}

pub fn format_date_text(text: &str, format: DateDisplayFormat) -> String {
    parse_display_date(text).map_or_else(|| text.to_string(), |date| format_date(date, format))
}

pub fn format_date_time_text(text: &str, format: DateDisplayFormat) -> String {
    if parse_iso_date(text.trim()).is_some() {
        return format_date_text(text, format);
    }
    parse_timestamp(text).map_or_else(
        || text.to_string(),
        |timestamp| {
            format!(
                "{}, {}",
                format_date(timestamp.date_naive(), format),
                format_clock_12h(timestamp).to_lowercase()
            )
        },
    )
}

pub fn format_clock_12h(time: DateTime<Local>) -> String {
    let (is_afternoon, hour) = time.hour12();
    let suffix = if is_afternoon { "PM" } else { "AM" };
    format!("{hour}:{:02} {suffix}", time.minute())
}

pub fn format_clock_24h(time: DateTime<Local>) -> String {
    format!("{:02}:{:02}", time.hour(), time.minute())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_calendar_dates_in_every_style() {
        let date = parse_iso_date("2026-08-23").unwrap();
        let formatted: Vec<String> = DateDisplayFormat::ALL
            .iter()
            .map(|format| format_date(date, *format))
            .collect();
        assert_eq!(
            formatted,
            ["08/23/2026", "23/08/2026", "August 23, 2026", "2026-08-23"]
        );
        assert_eq!(
            format_date_with_weekday(date, DateDisplayFormat::Us),
            "Sunday, 08/23/2026"
        );
    }

    #[test]
    fn keeps_text_that_is_not_a_date() {
        assert_eq!(format_date_text("soon", DateDisplayFormat::Us), "soon");
        assert_eq!(
            format_date_text("2026-02-30", DateDisplayFormat::Us),
            "2026-02-30"
        );
        assert_eq!(parse_iso_date("2026-2-3"), None);
        assert_eq!(parse_iso_date("20260-2-03"), None);
    }

    #[test]
    fn formats_local_timestamps() {
        assert_eq!(
            format_date_time_text("2026-08-23T15:04:00", DateDisplayFormat::Us),
            "08/23/2026, 3:04 pm"
        );
        assert_eq!(
            format_date_time_text("2026-08-23", DateDisplayFormat::Us),
            "08/23/2026"
        );
    }
}

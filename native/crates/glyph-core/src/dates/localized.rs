use chrono::{Datelike, NaiveDate};
use icu_calendar::{Date, Iso};
use icu_datetime::fieldsets::enums::{CalendarPeriodFieldSet, DateFieldSet};
use icu_datetime::fieldsets::{E, M, MD, MDE, Y, YM, YMD, YMDE};

use icu_datetime::range::DateRangeFormatter;
use icu_datetime::DateTimeFormatter;
use icu_decimal::{input::Decimal, DecimalFormatter};
use icu_locale_core::{locale, Locale};

use crate::language::AppLanguage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateStyle {
    Full,
    MonthDayYear,
    MonthDay,
    LongMonthDay,
    LongMonthDayYear,
    LongWeekdayMonthDay,
    LongMonth,
    LongMonthYear,
    ShortMonth,
    Year,
    LongWeekday,
    ShortWeekday,
    Numeric,
}

fn locale_for(language: AppLanguage) -> Locale {
    match language {
        AppLanguage::En => locale!("en"),
        AppLanguage::Es => locale!("es"),
        AppLanguage::Ja => locale!("ja"),
        AppLanguage::De => locale!("de"),
        AppLanguage::Fr => locale!("fr"),
        AppLanguage::Ko => locale!("ko"),
        AppLanguage::PtBr => locale!("pt-BR"),
        AppLanguage::Pl => locale!("pl"),
    }
}

enum Fields {
    Date(DateFieldSet),
    Period(CalendarPeriodFieldSet),
}

fn fields(style: DateStyle) -> Fields {
    match style {
        DateStyle::Full => Fields::Date(DateFieldSet::YMDE(YMDE::long())),
        DateStyle::MonthDayYear => Fields::Date(DateFieldSet::YMD(YMD::medium())),
        DateStyle::Numeric => Fields::Date(DateFieldSet::YMD(YMD::short())),
        DateStyle::MonthDay => Fields::Date(DateFieldSet::MD(MD::medium())),
        DateStyle::LongMonthDay => Fields::Date(DateFieldSet::MD(MD::long())),
        DateStyle::LongMonthDayYear => Fields::Date(DateFieldSet::YMD(YMD::long())),
        DateStyle::LongWeekdayMonthDay => Fields::Date(DateFieldSet::MDE(MDE::long())),
        DateStyle::LongMonth => Fields::Period(CalendarPeriodFieldSet::M(M::long())),
        DateStyle::LongWeekday => Fields::Date(DateFieldSet::E(E::long())),
        DateStyle::ShortWeekday => Fields::Date(DateFieldSet::E(E::short())),
        DateStyle::LongMonthYear => Fields::Period(CalendarPeriodFieldSet::YM(YM::long())),
        DateStyle::ShortMonth => Fields::Period(CalendarPeriodFieldSet::M(M::medium())),
        DateStyle::Year => Fields::Period(CalendarPeriodFieldSet::Y(Y::medium())),
    }
}

fn iso(date: NaiveDate) -> Date<Iso> {
    Date::try_new_iso(date.year(), date.month() as u8, date.day() as u8)
        .expect("a calendar date is a valid ISO date")
}

pub fn format_localized(date: NaiveDate, language: AppLanguage, style: DateStyle) -> String {
    let locale = locale_for(language).into();
    let date = iso(date);
    match fields(style) {
        Fields::Date(fields) => DateTimeFormatter::try_new(locale, fields)
            .map(|format| format.format(&date).to_string()),
        Fields::Period(fields) => DateTimeFormatter::try_new(locale, fields)
            .map(|format| format.format(&date).to_string()),
    }
    .expect("date patterns for every app language are compiled in")
}

pub fn format_localized_range(
    from: NaiveDate,
    to: NaiveDate,
    language: AppLanguage,
    style: DateStyle,
) -> String {
    let locale = locale_for(language).into();
    let (from, to) = (iso(from), iso(to));
    match fields(style) {
        Fields::Date(fields) => DateRangeFormatter::try_new(locale, fields)
            .map(|format| format.format(&from, &to).to_string()),
        Fields::Period(fields) => DateRangeFormatter::try_new(locale, fields)
            .map(|format| format.format(&from, &to).to_string()),
    }
    .expect("date patterns for every app language are compiled in")
}

pub fn format_weekday_short_date(date: NaiveDate, language: AppLanguage) -> String {
    let written = |style| format_localized(date, language, style);
    let short_date = written(DateStyle::MonthDay);
    written(DateStyle::LongWeekdayMonthDay).replace(&written(DateStyle::LongMonthDay), &short_date)
}

pub fn narrow_weekday(date: NaiveDate, language: AppLanguage) -> char {
    let days = match language {
        AppLanguage::En => ['S', 'M', 'T', 'W', 'T', 'F', 'S'],
        AppLanguage::De => ['S', 'M', 'D', 'M', 'D', 'F', 'S'],
        AppLanguage::Es => ['D', 'L', 'M', 'X', 'J', 'V', 'S'],
        AppLanguage::Ja => ['日', '月', '火', '水', '木', '金', '土'],
        AppLanguage::Fr => ['D', 'L', 'M', 'M', 'J', 'V', 'S'],
        AppLanguage::Ko => ['일', '월', '화', '수', '목', '금', '토'],
        AppLanguage::PtBr => ['D', 'S', 'T', 'Q', 'Q', 'S', 'S'],
        AppLanguage::Pl => ['N', 'P', 'W', 'Ś', 'C', 'P', 'S'],
    };
    days[date.weekday().num_days_from_sunday() as usize]
}

pub fn format_month_day(date: NaiveDate, language: AppLanguage, current_year: i32) -> String {
    let style = if date.year() == current_year {
        DateStyle::MonthDay
    } else {
        DateStyle::MonthDayYear
    };
    format_localized(date, language, style)
}

pub fn format_count(count: u64, language: AppLanguage) -> String {
    formatted(&Decimal::from(count), language)
}

pub fn format_decimal(digits: i64, decimal_places: u8, language: AppLanguage) -> String {
    let mut number = Decimal::from(digits);
    number.multiply_pow10(-i16::from(decimal_places));
    number.absolute.trim_end();
    formatted(&number, language)
}

fn formatted(number: &Decimal, language: AppLanguage) -> String {
    let formatter = DecimalFormatter::try_new(locale_for(language).into(), Default::default())
        .expect("number patterns for every app language are compiled in");
    formatter.format(number).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dates::parse_iso_date;

    #[test]
    fn short_dates_keep_the_whole_weekday() {
        let day = NaiveDate::from_ymd_opt(2026, 8, 20).unwrap();
        let cases = [
            (AppLanguage::En, "Thursday, Aug 20"),
            (AppLanguage::Es, "jueves, 20 ago"),
            (AppLanguage::Ja, "8月20日木曜日"),
            (AppLanguage::De, "Donnerstag, 20. Aug."),
            (AppLanguage::Fr, "jeudi 20 août"),
            (AppLanguage::Ko, "8월 20일 목요일"),
            (AppLanguage::PtBr, "quinta-feira, 20 de ago."),
            (AppLanguage::Pl, "czwartek, 20 sie"),
        ];
        for (language, expected) in cases {
            assert_eq!(format_weekday_short_date(day, language), expected);
        }
    }

    #[test]
    fn dates_follow_the_app_language() {
        let date = parse_iso_date("2026-10-17").unwrap();
        let formatted = |language, style| format_localized(date, language, style);
        assert_eq!(
            formatted(AppLanguage::En, DateStyle::Full),
            "Saturday, October 17, 2026"
        );
        assert_eq!(formatted(AppLanguage::En, DateStyle::MonthDay), "Oct 17");
        assert_eq!(
            formatted(AppLanguage::De, DateStyle::LongMonthDay),
            "17. Oktober"
        );
        assert_eq!(
            formatted(AppLanguage::Ja, DateStyle::LongMonthYear),
            "2026年10月"
        );
        assert_eq!(
            formatted(AppLanguage::En, DateStyle::LongMonthYear),
            "October 2026"
        );
        assert_eq!(narrow_weekday(date, AppLanguage::Fr), 'S');
        assert_eq!(
            format_month_day(date, AppLanguage::En, 2025),
            "Oct 17, 2026"
        );
    }

    #[test]
    fn ranges_share_their_common_parts() {
        let [from, to, later] =
            ["2026-08-17", "2026-08-23", "2026-09-02"].map(|day| parse_iso_date(day).unwrap());
        let range = |to| format_localized_range(from, to, AppLanguage::En, DateStyle::MonthDay);
        assert_eq!(range(to).replace('\u{2009}', " "), "Aug 17 – 23");
        assert_eq!(range(later).replace('\u{2009}', " "), "Aug 17 – Sep 2");
    }

    #[test]
    fn every_language_formats_every_style() {
        let date = parse_iso_date("2026-01-05").unwrap();
        for language in AppLanguage::ALL {
            for style in [
                DateStyle::Full,
                DateStyle::MonthDayYear,
                DateStyle::ShortMonth,
                DateStyle::Year,
                DateStyle::LongWeekday,
                DateStyle::ShortWeekday,
                DateStyle::Numeric,
            ] {
                assert!(!format_localized(date, *language, style).is_empty());
            }
        }
    }

    #[test]
    fn counts_use_local_separators() {
        assert_eq!(format_count(12_345, AppLanguage::En), "12,345");
        assert_eq!(format_count(12_345, AppLanguage::De), "12.345");
    }
}

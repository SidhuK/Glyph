use chrono::{Datelike as _, NaiveDate};
use glyph_core::{
    dates::{
        DateDisplayFormat, format_date, format_date_with_weekday,
        localized::{DateStyle, format_localized, format_month_day},
        parse_iso_date,
    },
    tasks::views::{DueBucket, due_bucket},
};
use gpui::{App, Hsla, SharedString};

use crate::{app::settings, i18n::app_language, t, theme::Theme};

pub fn due_tone(due: &str, today: NaiveDate, theme: &Theme) -> Hsla {
    let colors = &theme.colors;
    match due_bucket(Some(due), today) {
        DueBucket::Overdue => colors.palette_red,
        DueBucket::Today => colors.palette_green,
        DueBucket::Tomorrow => colors.text_color_brown,
        DueBucket::Week => colors.palette_purple,
        DueBucket::Later | DueBucket::None => colors.text_tertiary,
    }
}

pub fn compact_date(date: NaiveDate, today: NaiveDate, cx: &App) -> String {
    match settings(cx).ui.date_display_format {
        DateDisplayFormat::Friendly => format_month_day(date, app_language(), today.year()),
        format => format_date(date, format),
    }
}

pub fn full_date(date: NaiveDate, cx: &App) -> String {
    format_date_with_weekday(date, settings(cx).ui.date_display_format)
}

pub fn due_label(due: &str, today: NaiveDate, cx: &App) -> SharedString {
    let Some(date) = parse_iso_date(due) else {
        return due.to_owned().into();
    };
    match due_bucket(Some(due), today) {
        DueBucket::Today => t!("tasks.date.today"),
        DueBucket::Tomorrow => t!("tasks.date.tomorrow"),
        DueBucket::Week => format_localized(date, app_language(), DateStyle::ShortWeekday).into(),
        DueBucket::Overdue | DueBucket::Later | DueBucket::None => {
            compact_date(date, today, cx).into()
        }
    }
}

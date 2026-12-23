use chrono::{DateTime, Local, NaiveDate};
use glyph_core::{
    dates::{DateDisplayFormat, parse_timestamp},
    home::{HomeNoteAge, home_note_age, home_note_title},
};
use gpui::{App, SharedString};

use crate::{
    app::{minute, settings},
    i18n::app_language,
    t,
};

#[derive(Clone, Copy)]
pub(super) struct HomeDates {
    now: DateTime<Local>,
    format: DateDisplayFormat,
}

impl HomeDates {
    pub fn new(cx: &App) -> Self {
        Self {
            now: minute(cx).read(cx).now(),
            format: settings(cx).ui.date_display_format,
        }
    }

    pub fn today(&self) -> NaiveDate {
        self.now.date_naive()
    }

    pub fn title(&self, path: &str) -> SharedString {
        home_note_title(path, self.today(), self.format, app_language()).into()
    }

    pub fn age(&self, updated: Option<&str>) -> SharedString {
        let updated = updated.and_then(parse_timestamp);
        match home_note_age(updated, self.now, self.format, app_language()) {
            HomeNoteAge::Unknown => SharedString::default(),
            HomeNoteAge::JustNow => t!("home.justNow"),
            HomeNoteAge::Minutes(count) => t!("home.minutesAgo", count = count),
            HomeNoteAge::Hours(count) => t!("home.hoursAgo", count = count),
            HomeNoteAge::Yesterday => t!("home.yesterday"),
            HomeNoteAge::Date(date) => date.into(),
        }
    }
}

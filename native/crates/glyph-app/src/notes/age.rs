use glyph_core::dates::{
    DateDisplayFormat, format_date_text, parse_timestamp,
    relative::{RelativeTime, compact_relative_time},
};
use gpui::SharedString;

use crate::{i18n::app_language, t};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteAge {
    pub label: SharedString,
    pub date: Option<SharedString>,
}

impl NoteAge {
    pub fn of(updated: Option<&str>, now_ms: i64, format: DateDisplayFormat) -> Self {
        let Some(updated) = updated else {
            return Self {
                label: t!("folio.noDate"),
                date: None,
            };
        };
        let date: SharedString = format_date_text(updated, format).into();
        let label = match parse_timestamp(updated) {
            Some(time) => match compact_relative_time(time.timestamp_millis(), now_ms) {
                RelativeTime::JustNow => t!("folio.justNow"),
                elapsed => elapsed
                    .label(app_language())
                    .map_or_else(|| date.clone(), Into::into),
            },
            None => date.clone(),
        };
        Self {
            label,
            date: Some(date),
        }
    }
}

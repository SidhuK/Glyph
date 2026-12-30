use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CalendarAccess {
    NotDetermined,
    Granted,
    Denied,
}

#[derive(Debug, Serialize)]
pub struct AppleCalendar {
    pub id: String,
    pub title: String,
    pub account: String,
    pub color: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AppleCalendarEventsRequest {
    pub start_ms: i64,
    pub end_ms: i64,
    pub hidden_calendar_ids: Vec<String>,
    pub include_all_day: bool,
}

#[derive(Debug, Serialize)]
pub struct AppleCalendarEvent {
    pub key: String,
    pub title: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub is_all_day: bool,
    pub is_repeating: bool,
    pub calendar_title: String,
    pub calendar_color: Option<String>,
    pub location: Option<String>,
    pub attendees: Vec<String>,
    pub invite_text: Option<String>,
    pub url: Option<String>,
}

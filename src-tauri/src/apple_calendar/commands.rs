use std::collections::HashMap;

use rusqlite::OptionalExtension;
use tauri::{State, WebviewWindow};

use crate::{index::open_db, space::SpaceState};

use super::types::{AppleCalendar, AppleCalendarEvent, AppleCalendarEventsRequest, CalendarAccess};

#[cfg(target_os = "macos")]
use super::event_store;

#[cfg(not(target_os = "macos"))]
mod event_store {
    use super::{AppleCalendar, AppleCalendarEvent, AppleCalendarEventsRequest, CalendarAccess};

    pub fn access() -> CalendarAccess {
        CalendarAccess::Denied
    }

    pub fn request_access() -> Result<CalendarAccess, String> {
        Ok(CalendarAccess::Denied)
    }

    pub fn calendars() -> Vec<AppleCalendar> {
        Vec::new()
    }

    pub fn events(_: &AppleCalendarEventsRequest) -> Vec<AppleCalendarEvent> {
        Vec::new()
    }
}

#[tauri::command]
pub async fn apple_calendar_access() -> Result<CalendarAccess, String> {
    tauri::async_runtime::spawn_blocking(event_store::access)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn apple_calendar_request_access() -> Result<CalendarAccess, String> {
    tauri::async_runtime::spawn_blocking(event_store::request_access)
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn apple_calendar_list() -> Result<Vec<AppleCalendar>, String> {
    tauri::async_runtime::spawn_blocking(event_store::calendars)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn apple_calendar_events(
    request: AppleCalendarEventsRequest,
) -> Result<Vec<AppleCalendarEvent>, String> {
    tauri::async_runtime::spawn_blocking(move || event_store::events(&request))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn apple_calendar_event_notes(
    window: WebviewWindow,
    state: State<'_, SpaceState>,
    event_keys: Vec<String>,
) -> Result<HashMap<String, String>, String> {
    let root = state.root_for_window(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let conn = open_db(&root)?;
        let mut statement = conn
            .prepare(
                "SELECT n.path FROM note_properties p JOIN notes n ON n.id = p.note_id
                 WHERE p.key = 'event' AND p.value_text = ?
                 ORDER BY n.created ASC, n.path ASC LIMIT 1",
            )
            .map_err(|error| error.to_string())?;
        let mut paths = HashMap::new();
        for key in event_keys {
            let path = statement
                .query_row([&key], |row| row.get(0))
                .optional()
                .map_err(|error| error.to_string())?;
            if let Some(path) = path {
                paths.insert(key, path);
            }
        }
        Ok(paths)
    })
    .await
    .map_err(|error| error.to_string())?
}

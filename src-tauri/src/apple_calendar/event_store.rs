use std::collections::HashSet;
use std::sync::mpsc;

use block2::RcBlock;
use chrono::{DateTime, Local};
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::Bool;
use objc2::{msg_send, sel, ClassType};
use objc2_app_kit::{NSColor, NSColorSpace};
use objc2_event_kit::{
    EKAuthorizationStatus, EKCalendar, EKEntityType, EKEvent, EKEventStatus, EKEventStore,
    EKParticipant, EKParticipantStatus, EKParticipantType,
};
use objc2_foundation::{NSArray, NSDate, NSError, NSString};

use super::types::{AppleCalendar, AppleCalendarEvent, AppleCalendarEventsRequest, CalendarAccess};

const DETACHED_OCCURRENCE_MARKER: &str = "/RID=";

pub fn access() -> CalendarAccess {
    match unsafe { EKEventStore::authorizationStatusForEntityType(EKEntityType::Event) } {
        EKAuthorizationStatus::NotDetermined => CalendarAccess::NotDetermined,
        EKAuthorizationStatus::FullAccess => CalendarAccess::Granted,
        _ => CalendarAccess::Denied,
    }
}

pub fn request_access() -> Result<CalendarAccess, String> {
    autoreleasepool(|_| {
        let (sender, receiver) = mpsc::channel();
        let completion = RcBlock::new(move |_granted: Bool, error: *mut NSError| {
            let message =
                unsafe { error.as_ref() }.map(|error| error.localizedDescription().to_string());
            let _ = sender.send(message);
        });
        let store = unsafe { EKEventStore::new() };
        let asks_for_full_access = EKEventStore::class()
            .instance_method(sel!(requestFullAccessToEventsWithCompletion:))
            .is_some();
        if asks_for_full_access {
            unsafe { store.requestFullAccessToEventsWithCompletion(RcBlock::as_ptr(&completion)) };
        } else {
            #[allow(deprecated)]
            unsafe {
                store.requestAccessToEntityType_completion(
                    EKEntityType::Event,
                    RcBlock::as_ptr(&completion),
                );
            }
        }
        let failure = receiver.recv().map_err(|error| error.to_string())?;
        match access() {
            CalendarAccess::NotDetermined => Err(failure.unwrap_or_else(|| {
                "macOS did not show the calendar permission prompt".to_string()
            })),
            access => Ok(access),
        }
    })
}

pub fn calendars() -> Vec<AppleCalendar> {
    autoreleasepool(|_| {
        let store = unsafe { EKEventStore::new() };
        let mut calendars: Vec<_> = event_calendars(&store)
            .iter()
            .map(|calendar| AppleCalendar {
                id: unsafe { calendar.calendarIdentifier() }.to_string(),
                title: unsafe { calendar.title() }.to_string(),
                account: unsafe { calendar.source() }
                    .map(|source| unsafe { source.title() }.to_string())
                    .unwrap_or_default(),
                color: calendar_color(calendar),
            })
            .collect();
        calendars.sort_by_key(|calendar| {
            (
                calendar.account.to_lowercase(),
                calendar.title.to_lowercase(),
            )
        });
        calendars
    })
}

pub fn events(request: &AppleCalendarEventsRequest) -> Vec<AppleCalendarEvent> {
    autoreleasepool(|_| {
        let store = unsafe { EKEventStore::new() };
        let visible: Vec<_> = event_calendars(&store)
            .into_iter()
            .filter(|calendar| {
                let id = unsafe { calendar.calendarIdentifier() }.to_string();
                !request.hidden_calendar_ids.contains(&id)
            })
            .collect();
        if visible.is_empty() {
            return Vec::new();
        }
        let predicate = unsafe {
            store.predicateForEventsWithStartDate_endDate_calendars(
                &ns_date(request.start_ms),
                &ns_date(request.end_ms),
                Some(&NSArray::from_retained_slice(&visible)),
            )
        };
        let mut events: Vec<_> = unsafe { store.eventsMatchingPredicate(&predicate) }
            .iter()
            .filter(|event| request.include_all_day || !unsafe { event.isAllDay() })
            .filter(|event| is_attending(event))
            .map(|event| calendar_event(&event))
            .filter(|event| {
                event.start_ms < request.end_ms
                    && (event.end_ms > request.start_ms || event.start_ms >= request.start_ms)
            })
            .collect();
        events.sort_by(|left, right| {
            right
                .is_all_day
                .cmp(&left.is_all_day)
                .then_with(|| left.start_ms.cmp(&right.start_ms))
                .then_with(|| left.title.to_lowercase().cmp(&right.title.to_lowercase()))
        });
        let mut seen = HashSet::new();
        events.retain(|event| seen.insert(event.key.clone()));
        events
    })
}

fn event_calendars(store: &EKEventStore) -> Vec<Retained<EKCalendar>> {
    unsafe { store.calendarsForEntityType(EKEntityType::Event) }.to_vec()
}

fn is_attending(event: &EKEvent) -> bool {
    if unsafe { event.status() } == EKEventStatus::Canceled {
        return false;
    }
    let attendees = unsafe { event.attendees() };
    !attendees.is_some_and(|attendees| {
        attendees.iter().any(|attendee| unsafe {
            attendee.isCurrentUser()
                && attendee.participantStatus() == EKParticipantStatus::Declined
        })
    })
}

fn calendar_event(event: &EKEvent) -> AppleCalendarEvent {
    let title: Option<Retained<NSString>> = unsafe { msg_send![event, title] };
    let is_repeating = unsafe { event.hasRecurrenceRules() || event.isDetached() };
    let calendar = unsafe { event.calendar() };
    let attendees = unsafe { event.attendees() }
        .map(|attendees| {
            attendees
                .iter()
                .filter_map(|attendee| attendee_name(&attendee))
                .collect()
        })
        .unwrap_or_default();

    AppleCalendarEvent {
        key: event_key(event, is_repeating),
        title: title.map(|title| title.to_string()).unwrap_or_default(),
        start_ms: unsafe { epoch_ms(&event.startDate()) },
        end_ms: unsafe { epoch_ms(&event.endDate()) },
        is_all_day: unsafe { event.isAllDay() },
        is_repeating,
        calendar_title: calendar
            .as_ref()
            .map(|calendar| unsafe { calendar.title() }.to_string())
            .unwrap_or_default(),
        calendar_color: calendar.as_deref().and_then(calendar_color),
        location: non_empty(unsafe { event.location() }),
        attendees,
        invite_text: non_empty(unsafe { event.notes() }),
        url: non_empty(unsafe { event.URL() }.and_then(|url| url.absoluteString())),
    }
}

fn event_key(event: &EKEvent, is_repeating: bool) -> String {
    let identifier = non_empty(unsafe { event.calendarItemExternalIdentifier() })
        .unwrap_or_else(|| unsafe { event.calendarItemIdentifier() }.to_string());
    let series = identifier
        .split_once(DETACHED_OCCURRENCE_MARKER)
        .map_or(identifier.as_str(), |(series, _)| series);
    let occurrence = unsafe { event.occurrenceDate() }
        .filter(|_| is_repeating)
        .and_then(|date| DateTime::from_timestamp_millis(epoch_ms(&date)));
    match occurrence {
        None => series.to_string(),
        Some(date) if unsafe { event.isAllDay() } => {
            format!("{series}/{}", date.with_timezone(&Local).format("%Y-%m-%d"))
        }
        Some(date) => format!("{series}/{}", date.format("%Y-%m-%dT%H:%M:%SZ")),
    }
}

fn attendee_name(attendee: &EKParticipant) -> Option<String> {
    let kind = unsafe { attendee.participantType() };
    if kind == EKParticipantType::Room || kind == EKParticipantType::Resource {
        return None;
    }
    let name = non_empty(unsafe { attendee.name() })?;
    match name.split_once('@') {
        Some((mailbox, _)) if !name.contains(' ') => Some(mailbox.to_string()),
        _ => Some(name),
    }
}

fn calendar_color(calendar: &EKCalendar) -> Option<String> {
    let color: Option<Retained<NSColor>> = unsafe { msg_send![calendar, color] };
    let color = color?.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
    let channel = |value: f64| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    Some(format!(
        "#{:02x}{:02x}{:02x}",
        channel(color.redComponent()),
        channel(color.greenComponent()),
        channel(color.blueComponent())
    ))
}

fn non_empty(value: Option<Retained<NSString>>) -> Option<String> {
    value
        .map(|value| value.to_string().trim().to_string())
        .filter(|value| !value.is_empty())
}

fn ns_date(epoch_ms: i64) -> Retained<NSDate> {
    NSDate::dateWithTimeIntervalSince1970(epoch_ms as f64 / 1000.0)
}

fn epoch_ms(date: &NSDate) -> i64 {
    (date.timeIntervalSince1970() * 1000.0).round() as i64
}

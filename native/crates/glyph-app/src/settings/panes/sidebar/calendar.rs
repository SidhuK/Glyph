use glyph_core::settings::{
    SidebarCalendarDayClick, SidebarCalendarLayout, SidebarCalendarSettings,
    app_settings::SIDEBAR_CALENDAR, setting_write,
};
use gpui::{App, IntoElement, div, prelude::*, px};

use super::text;
use crate::{
    settings::{
        pane::Pane,
        parts::{Label, ROW_INSET, SettingsRow},
    },
    ui::{Segment, SegmentedControl},
};

fn change(pane: &Pane, cx: &mut App, change: impl FnOnce(&mut SidebarCalendarSettings)) {
    let mut calendar = pane.settings(cx).ui.sidebar_calendar.clone();
    change(&mut calendar);
    pane.save(cx, move |core, _| {
        setting_write(core, &SIDEBAR_CALENDAR, &calendar)
    });
}

fn option(name: &'static str) -> SettingsRow {
    let label = Label::new(text(&format!("calendarOptions.{name}.label")));
    SettingsRow::new(name, label)
        .help(text(&format!("calendarOptions.{name}.description")))
        .nested()
}

pub(super) fn calendar_options(pane: &Pane, cx: &App) -> impl IntoElement + use<> {
    let calendar = &pane.settings(cx).ui.sidebar_calendar;
    let segment = |group: &str, id: &str| text(&format!("calendarOptions.{group}.{id}"));
    let layouts = SidebarCalendarLayout::ALL.iter();
    let layouts = layouts.map(|layout| Segment::new(*layout, segment("layout", layout.as_str())));
    let clicks = SidebarCalendarDayClick::ALL.iter();
    let clicks = clicks.map(|click| Segment::new(*click, segment("dayClick", click.as_str())));
    let (writer, summary, clicker) = (pane.clone(), pane.clone(), pane.clone());
    div()
        .flex()
        .flex_col()
        .mt(px(-6.))
        .mx(px(ROW_INSET))
        .mb(px(8.))
        .child(
            option("layout").control(
                SegmentedControl::new(
                    "calendar-layout",
                    calendar.layout,
                    layouts.collect(),
                    move |layout, _, cx| change(&writer, cx, |calendar| calendar.layout = layout),
                )
                .compact(),
            ),
        )
        .child(
            option("daySummary").toggle(calendar.show_day_summary, move |shown, _, cx| {
                change(&summary, cx, |calendar| calendar.show_day_summary = shown);
            }),
        )
        .child(
            option("dayClick").control(
                SegmentedControl::new(
                    "calendar-day-click",
                    calendar.day_click,
                    clicks.collect(),
                    move |click, _, cx| change(&clicker, cx, |calendar| calendar.day_click = click),
                )
                .compact(),
            ),
        )
}

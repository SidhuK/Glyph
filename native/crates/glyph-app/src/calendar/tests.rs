use chrono::NaiveDate;
use glyph_core::{
    api::SidebarCalendarSettings,
    dates::iso_date,
    settings::{
        SettingsScope, SidebarCalendarDayClick, SidebarCalendarLayout, SidebarItem,
        SidebarVisibility,
        app_settings::{SIDEBAR_CALENDAR, SIDEBAR_VISIBILITY},
        setting_write, space_setting_write,
        space_settings::{DAILY_NOTES_FOLDER, DAILY_NOTES_WEEKLY_NOTES},
    },
};
use gpui::{MouseButton, TestAppContext};

use crate::{
    app::{day, settings},
    shell::{calendar_palette, testing::OpenedSpace, tests::paths},
};

fn open<'a>(
    day_click: SidebarCalendarDayClick,
    files: &[(&str, &str)],
    cx: &'a mut TestAppContext,
) -> OpenedSpace<'a> {
    let mut opened = OpenedSpace::prepared(
        files,
        |app| {
            let mut visible = SidebarVisibility::default();
            visible.set(SidebarItem::Calendar, true);
            setting_write(&app.core, &SIDEBAR_VISIBILITY, &visible).unwrap();
            let calendar = SidebarCalendarSettings {
                day_click,
                ..Default::default()
            };
            setting_write(&app.core, &SIDEBAR_CALENDAR, &calendar).unwrap();
        },
        cx,
    );
    let (core, scope) = (
        opened.app.core.clone(),
        SettingsScope::Space(opened.context.space.to_string()),
    );
    let folder = Some("Daily".to_owned());
    space_setting_write(&core, &DAILY_NOTES_FOLDER, &folder, &scope).unwrap();
    space_setting_write(&core, &DAILY_NOTES_WEEKLY_NOTES, &true, &scope).unwrap();
    opened.wait();
    opened
}

fn today(opened: &mut OpenedSpace) -> NaiveDate {
    opened.cx.update(|_, cx| {
        let day = day(cx).clone();
        day.read(cx).today()
    })
}

fn calendar(opened: &mut OpenedSpace) -> SidebarCalendarSettings {
    opened
        .cx
        .update(|_, cx| settings(cx).ui.sidebar_calendar.clone())
}

#[gpui::test]
fn opening_a_day_creates_its_daily_note(cx: &mut TestAppContext) {
    let mut opened = open(SidebarCalendarDayClick::Open, &[("A.md", "")], cx);
    let today = iso_date(today(&mut opened));
    opened.click(&format!("calendar-day-{today}"), 1);
    opened.wait();
    let path = format!("Daily/{today}.md");
    assert_eq!(
        paths(&opened.context, opened.cx),
        std::slice::from_ref(&path)
    );
    assert!(!opened.text(&path).is_empty());
}

#[gpui::test]
fn a_selected_day_shows_its_notes_until_it_is_clicked_again(cx: &mut TestAppContext) {
    let mut opened = open(SidebarCalendarDayClick::Select, &[("A.md", "")], cx);
    let today = iso_date(today(&mut opened));
    let selector = format!("calendar-day-{today}");
    opened.click(&selector, 1);
    assert!(opened.is_shown("daily-note"));
    opened.click(&selector, 1);
    opened.wait();
    assert_eq!(
        paths(&opened.context, opened.cx),
        [format!("Daily/{today}.md")]
    );
}

#[gpui::test]
fn folding_and_the_layout_are_remembered(cx: &mut TestAppContext) {
    let mut opened = open(SidebarCalendarDayClick::Select, &[("A.md", "")], cx);
    let today = iso_date(today(&mut opened));
    opened.click("calendar-fold", 1);
    opened.wait();
    assert!(calendar(&mut opened).collapsed);
    assert!(!opened.is_shown(&format!("calendar-day-{today}")));
    opened.click("calendar-fold", 1);
    opened.wait();
    assert!(opened.is_shown(&format!("calendar-day-{today}")));
    opened.press("sidebar-calendar", MouseButton::Right, 1);
    assert_eq!(calendar(&mut opened).layout, SidebarCalendarLayout::Month);
}

#[gpui::test]
fn the_palette_calendar_closes_when_a_note_opens(cx: &mut TestAppContext) {
    let mut opened = open(SidebarCalendarDayClick::Select, &[("A.md", "")], cx);
    let context = opened.context.clone();
    opened.cx.update(|window, cx| {
        let open = calendar_palette(cx).expect("the calendar is registered");
        open(&context, window, cx);
    });
    opened.cx.run_until_parked();
    assert!(opened.is_shown("calendar-palette"));
    opened.cx.simulate_keystrokes("enter");
    opened.wait();
    assert!(!opened.is_shown("calendar-palette"));
    assert_eq!(paths(&opened.context, opened.cx).len(), 1);
}

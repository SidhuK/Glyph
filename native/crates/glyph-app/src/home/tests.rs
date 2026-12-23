use std::collections::BTreeSet;

use chrono::{Datelike as _, Local, NaiveDate};
use glyph_core::{
    api::setting_write,
    folio::FolioScope,
    settings::{
        FolioArea, FolioDetail, FolioVisibility,
        app_settings::{FOLIO_MODE, FOLIO_VISIBILITY},
    },
};
use gpui::{Bounds, KeyUpEvent, Keystroke, Pixels, TestAppContext, point, px};

use crate::{
    app::testing::TestApp,
    shell::{Section, testing::OpenedSpace},
};

const NOTES: &[(&str, &str)] = &[
    ("Welcome.md", "Hello\n"),
    ("Work/Plan.md", "# Plan\n\n- [ ] one #team\n"),
    ("Work/Deep/Idea.md", "Idea\n"),
    ("Life/Trip.md", "Trip\n"),
];

fn card(path: &str) -> String {
    format!("home-card:{path}")
}

fn folder(path: &str) -> String {
    format!("home-folder:{path}")
}

fn open<'a>(cx: &'a mut TestAppContext) -> OpenedSpace<'a> {
    let folio_off = |app: &TestApp| setting_write(&app.core, &FOLIO_MODE, &false).unwrap();
    let mut space = OpenedSpace::prepared(NOTES, folio_off, cx);
    let context = space.context.clone();
    space
        .cx
        .update(|_, cx| context.open_section(Section::AllNotes, cx));
    space.wait();
    space
}

fn shown(space: &mut OpenedSpace) -> BTreeSet<&'static str> {
    let paths = NOTES.iter().map(|(path, _)| *path);
    paths.filter(|path| space.is_shown(&card(path))).collect()
}

fn scope(space: &mut OpenedSpace) -> FolioScope {
    let sidebar = space.context.sidebar.clone();
    space.cx.read(|cx| sidebar.read(cx).scope().clone())
}

fn days(space: &mut OpenedSpace) -> Bounds<Pixels> {
    space.cx.debug_bounds("year-days").unwrap()
}

fn click_today(space: &mut OpenedSpace) {
    let today = Local::now().date_naive();
    let start = glyph_core::dates::month_grid::start_of_week(today, chrono::Weekday::Sun);
    let row = (today - start).num_days() as f32;
    let bounds = days(space);
    let pitch = (bounds.size.height - px(8.)) / 7.;
    let at = point(
        bounds.right() - px(4.) - pitch / 2.,
        bounds.top() + px(4.) + pitch * (row + 0.4),
    );
    space.cx.simulate_click(at, gpui::Modifiers::default());
    space.wait();
}

#[gpui::test]
fn folders_open_and_escape_leads_back_up(cx: &mut TestAppContext) {
    let mut space = open(cx);
    assert_eq!(shown(&mut space).len(), NOTES.len());
    assert!(space.is_shown(&folder("Work")) && space.is_shown(&folder("Life")));

    space.click(&folder("Work"), 1);
    space.wait();
    assert_eq!(scope(&mut space), FolioScope::Folder("Work".into()));
    let inside = BTreeSet::from(["Work/Plan.md", "Work/Deep/Idea.md"]);
    assert_eq!(shown(&mut space), inside);
    assert!(space.is_shown(&folder("Work/Deep")) && !space.is_shown(&folder("Life")));

    space.click(&folder("Work/Deep"), 1);
    space.wait();
    assert_eq!(shown(&mut space), BTreeSet::from(["Work/Deep/Idea.md"]));
    space.cx.simulate_keystrokes("escape");
    space.wait();
    assert_eq!(shown(&mut space), inside);
    space.cx.simulate_keystrokes("escape");
    space.wait();
    assert_eq!(shown(&mut space).len(), NOTES.len());
}

#[gpui::test]
fn a_card_opens_its_note(cx: &mut TestAppContext) {
    let mut space = open(cx);
    space.click(&card("Life/Trip.md"), 1);
    space.wait();
    let context = space.context.clone();
    let open = space.cx.read(|cx| context.open_path(cx));
    assert_eq!(open.as_deref(), Some("Life/Trip.md"));
}

#[gpui::test]
fn the_page_follows_notes_that_change_elsewhere(cx: &mut TestAppContext) {
    let mut space = open(cx);
    space.save_elsewhere("New/Fresh.md", "Fresh\n".into());
    space.wait();
    assert!(space.is_shown(&card("New/Fresh.md")));
    assert!(space.is_shown(&folder("New")));
}

#[gpui::test]
fn a_tag_shows_only_its_notes_until_it_is_closed(cx: &mut TestAppContext) {
    let mut space = open(cx);
    let context = space.context.clone();
    space
        .cx
        .update(|_, cx| context.browse(FolioScope::Tag("team".into()), cx));
    space.wait();
    assert_eq!(shown(&mut space), BTreeSet::from(["Work/Plan.md"]));
    space.click("home-close", 1);
    space.wait();
    assert_eq!(shown(&mut space).len(), NOTES.len());
}

#[gpui::test]
fn a_day_of_the_year_narrows_the_cards(cx: &mut TestAppContext) {
    let mut space = open(cx);
    space.click("unfold-year", 1);
    space.wait();
    assert!(!space.is_shown("unfold-year") && space.is_shown("fold-year"));
    click_today(&mut space);
    assert!(space.is_shown("home-close"));
    assert_eq!(shown(&mut space).len(), NOTES.len());
    click_today(&mut space);
    assert!(!space.is_shown("home-close"));

    space.click("older-year", 1);
    space.wait();
    let month = NaiveDate::from_ymd_opt(Local::now().year(), 1, 1).unwrap();
    space.click(&format!("year-month:{month}"), 1);
    space.wait();
    assert!(space.is_shown("home-close"));
    space.click("home-close", 1);
    space.wait();
    space.click("fold-year", 1);
    space.wait();
    assert!(space.is_shown("unfold-year"));
}

#[gpui::test]
fn hidden_folders_year_and_card_parts_leave_the_page(cx: &mut TestAppContext) {
    let mut space = open(cx);
    space.click("unfold-year", 1);
    space.wait();
    click_today(&mut space);
    assert!(space.is_shown("home-close"));
    let height = |space: &mut OpenedSpace| {
        let bounds = space.cx.debug_bounds("home-card:Welcome.md").unwrap();
        f32::from(bounds.size.height)
    };
    let before = height(&mut space);
    let mut visibility = FolioVisibility::default();
    visibility.set(FolioArea::Page, FolioDetail::Folders, false);
    visibility.set(FolioArea::Page, FolioDetail::Year, false);
    for detail in FolioArea::Card.details() {
        visibility.set(FolioArea::Card, *detail, false);
    }
    setting_write(&space.app.core, &FOLIO_VISIBILITY, &visibility).unwrap();
    space.wait();
    assert!(!space.is_shown(&folder("Work")) && !space.is_shown("fold-year"));
    assert!(!space.is_shown("home-close"));
    assert_eq!(shown(&mut space).len(), NOTES.len());
    assert_eq!((before, height(&mut space)), (118., 47.));
}

#[gpui::test]
fn an_empty_pane_shows_the_page_only_in_folio_mode(cx: &mut TestAppContext) {
    let mut space = OpenedSpace::with(NOTES, cx);
    space.wait();
    assert!(space.is_shown("notes-home"));
    setting_write(&space.app.core, &FOLIO_MODE, &false).unwrap();
    space.wait();
    assert!(!space.is_shown("notes-home"));
}

#[gpui::test]
fn the_grid_is_used_from_the_keyboard(cx: &mut TestAppContext) {
    let mut space = open(cx);
    space.click("unfold-year", 1);
    space.wait();
    click_today(&mut space);
    space.cx.simulate_keystrokes("left up enter");
    space.wait();
    assert!(space.is_shown("home-close"));
    space.cx.simulate_keystrokes("down right enter");
    space.wait();
    assert!(!space.is_shown("home-close"));
    space.cx.simulate_keystrokes("escape");
    space.wait();
    assert!(space.is_shown("unfold-year"));
}

fn enter_before_the_year(steps: usize, space: &mut OpenedSpace) {
    space.click("unfold-year", 1);
    space.wait();
    for _ in 0..steps {
        space.cx.update(|window, cx| window.focus_prev(cx));
        space.cx.run_until_parked();
    }
    space.cx.simulate_keystrokes("enter");
    let keystroke = Keystroke::parse("enter").unwrap();
    space.cx.simulate_event(KeyUpEvent { keystroke });
    space.wait();
}

#[gpui::test]
fn cards_are_the_last_stops_before_the_year(cx: &mut TestAppContext) {
    let mut space = open(cx);
    enter_before_the_year(NOTES.len(), &mut space);
    let context = space.context.clone();
    assert!(space.cx.read(|cx| context.open_path(cx)).is_some());
}

#[gpui::test]
fn folders_are_reached_before_cards(cx: &mut TestAppContext) {
    let mut space = open(cx);
    enter_before_the_year(NOTES.len() + 1, &mut space);
    assert!(matches!(scope(&mut space), FolioScope::Folder(_)));
}

#[gpui::test]
fn the_home_page_returns_with_its_last_cards(cx: &mut TestAppContext) {
    let mut space = open(cx);
    let context = space.context.clone();
    let go = |space: &mut OpenedSpace, section| {
        let context = context.clone();
        space.cx.update(|_, cx| context.open_section(section, cx));
    };
    go(&mut space, Section::Inbox);
    space.wait();
    assert!(!space.is_shown(&card("Welcome.md")));
    go(&mut space, Section::AllNotes);
    space.cx.update(|window, _| window.refresh());
    assert!(space.is_shown(&card("Welcome.md")));
}

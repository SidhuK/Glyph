use glyph_core::{api::space_write_text, dates::iso_date};
use gpui::{Entity, TestAppContext};

use crate::{
    app::day,
    commands::Command,
    shell::{testing::OpenedSpace, tests::run},
};

const NOTE: &str = "Work/Plan.md";
const BODY: &str =
    "---\n# kept\ntags:   [a]\n---\n\n* [ ]   First  thing #home\r\n- [ ] Second\n\ttail  \n";

fn open<'a>(text: &str, cx: &'a mut TestAppContext) -> OpenedSpace<'a> {
    let opened = OpenedSpace::with(&[(NOTE, text)], cx);
    run(Command::OpenTasks, opened.cx);
    opened
}

fn show_all(opened: &mut OpenedSpace) {
    opened.click("tasks-all", 1);
}

fn status_of(text: &str, title: &str) -> String {
    let line = text.find(title).unwrap();
    let start = text[..line].rfind('\n').map_or(0, |end| end + 1);
    format!("task-status-{start}")
}

fn today(opened: &mut OpenedSpace) -> String {
    opened.cx.update(|_, cx| {
        let day: Entity<_> = day(cx).clone();
        iso_date(day.read(cx).today())
    })
}

#[gpui::test]
fn checking_a_task_off_changes_only_its_own_line(cx: &mut TestAppContext) {
    let mut opened = open(BODY, cx);
    show_all(&mut opened);
    opened.click(&status_of(BODY, "First"), 1);
    let today = today(&mut opened);
    let expected = BODY
        .replace("* [ ]", "* [x]")
        .replace("#home", &format!("#home  [completion:: {today}]"));
    assert_eq!(opened.text(NOTE), expected);
    opened.wait();
    opened.click("undo", 1);
    assert_eq!(opened.text(NOTE), BODY);
}

#[gpui::test]
fn a_task_that_moved_is_found_before_it_is_written(cx: &mut TestAppContext) {
    let mut opened = open(BODY, cx);
    show_all(&mut opened);
    let moved = BODY.replace("\n\n*", "\n\n- [ ] Added above\n\n*");
    let window = opened.context.window.clone();
    space_write_text(
        &opened.app.core,
        &window,
        NOTE.to_owned(),
        moved.clone(),
        None,
    )
    .unwrap();
    opened.click(&status_of(BODY, "Second"), 1);
    let today = today(&mut opened);
    let expected = moved.replace(
        "- [ ] Second",
        &format!("- [x] Second  [completion:: {today}]"),
    );
    assert_eq!(opened.text(NOTE), expected);
}

#[gpui::test]
fn a_note_changed_outside_the_app_is_not_written_over(cx: &mut TestAppContext) {
    let mut opened = open(BODY, cx);
    show_all(&mut opened);
    let changed = BODY.replace("Second", "Something else entirely");
    std::fs::write(opened.context.absolute(NOTE), &changed).unwrap();
    opened.click(&status_of(BODY, "Second"), 1);
    assert_eq!(opened.text(NOTE), changed);
}

#[gpui::test]
fn the_list_follows_notes_saved_elsewhere(cx: &mut TestAppContext) {
    let mut opened = open(BODY, cx);
    show_all(&mut opened);
    let longer = format!("{BODY}- [ ] Third\n");
    let third = status_of(&longer, "Third");
    assert!(!opened.is_shown(&third));
    opened.save_elsewhere(NOTE, longer);
    assert!(opened.is_shown(&third));
}

#[gpui::test]
fn a_task_dropped_on_a_lane_takes_its_status(cx: &mut TestAppContext) {
    let mut opened = open(BODY, cx);
    show_all(&mut opened);
    opened.click("tasks-display", 1);
    opened.click("tasks-layout-board", 1);
    opened.cx.simulate_keystrokes("escape");
    let lane = opened.middle("lane-in_progress");
    let card = status_of(BODY, "Second").replace("task-status", "card-title");
    opened.drag(&card, lane);
    assert_eq!(
        opened.text(NOTE),
        BODY.replace("- [ ] Second", "- [/] Second")
    );
}

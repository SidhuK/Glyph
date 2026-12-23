use std::time::Duration;

use futures::FutureExt as _;
use glyph_core::space_changes::PathChange;
use gpui::TestAppContext;

use super::page::{Drawn, EMPTY, PATH};
use crate::{
    canvas::editor::messages::{HostMessage, LoadProblem, PageMessage},
    shell::testing::OpenedSpace,
};

const DRAWN: &str = "{\"type\":\"excalidraw\",\"elements\":[1]}";
const ELSEWHERE: &str = "{\"type\":\"excalidraw\",\"elements\":[9]}";
const COPY: &str = "Plans/Sketch (unsaved edits).excalidraw";
const LONGER_THAN_THE_PATIENCE: Duration = Duration::from_secs(11);

#[gpui::test]
fn a_newer_file_wins_over_a_late_save(cx: &mut TestAppContext) {
    let mut drawn = Drawn::open(EMPTY, cx);
    let context = drawn.space.context.clone();
    drawn.page().draw(DRAWN);
    drawn.space.cx.run_until_parked();
    std::thread::sleep(Duration::from_millis(20));
    std::fs::write(context.absolute(PATH), ELSEWHERE).unwrap();
    drawn.settle();
    assert_eq!(drawn.space.text(PATH), ELSEWHERE);
    assert_eq!(drawn.page().loads().last().unwrap().1, ELSEWHERE);
    assert_eq!(drawn.space.text(COPY), DRAWN);
    assert!(!drawn.is_dirty(PATH));
}

#[gpui::test]
fn closing_a_canvas_that_changed_on_disk_keeps_both(cx: &mut TestAppContext) {
    let mut drawn = Drawn::open(EMPTY, cx);
    let context = drawn.space.context.clone();
    drawn.page().draw(DRAWN);
    drawn.space.cx.run_until_parked();
    std::thread::sleep(Duration::from_millis(20));
    std::fs::write(context.absolute(PATH), ELSEWHERE).unwrap();
    drawn.space.cx.update(|_, cx| {
        context.navigation.update(cx, |navigation, cx| {
            let path = PATH.to_owned();
            let recursive = false;
            navigation.follow(&PathChange::Remove { path, recursive }, cx);
        });
    });
    drawn.settle();
    assert_eq!(drawn.space.text(PATH), ELSEWHERE);
    assert_eq!(drawn.space.text(COPY), DRAWN);
}

#[gpui::test]
fn a_page_that_does_not_answer_never_writes(cx: &mut TestAppContext) {
    let mut drawn = Drawn::open(EMPTY, cx);
    drawn.page().draw(DRAWN);
    drawn.page().go_silent();
    drawn.space.cx.run_until_parked();
    let saves = drawn.space.context.saves.clone();
    let saved = drawn.space.cx.update(|_, cx| saves.flush(cx));
    drawn
        .space
        .cx
        .executor()
        .advance_clock(LONGER_THAN_THE_PATIENCE);
    drawn.space.cx.run_until_parked();
    let error = saved.now_or_never().unwrap().unwrap_err();
    assert!(error.contains("did not answer"), "{error}");
    assert_eq!(drawn.space.text(PATH), EMPTY);
    assert!(drawn.is_dirty(PATH));
    assert!(drawn.space.is_shown("canvas-notice"));
}

#[gpui::test]
fn a_canvas_that_cannot_be_read_is_left_alone(cx: &mut TestAppContext) {
    let mut drawn = Drawn::prepared("{ broken", cx);
    let page = drawn.page();
    page.go_silent();
    page.say(PageMessage::Ready);
    page.say(PageMessage::LoadFailed {
        revision: 1,
        reason: LoadProblem::Document,
        message: "invalid file".into(),
    });
    page.say(PageMessage::Changed);
    drawn.settle();
    assert!(drawn.space.is_shown("canvas-notice"));
    assert!(!drawn.space.is_shown("canvas-page"));
    assert!(!drawn.is_dirty(PATH));
    assert_eq!(drawn.space.text(PATH), "{ broken");
    let was_read = |message: &HostMessage| matches!(message, HostMessage::Read { .. });
    assert!(!page.heard().iter().any(was_read));
}

#[gpui::test]
fn a_page_that_stops_says_so(cx: &mut TestAppContext) {
    let mut drawn = Drawn::open(EMPTY, cx);
    drawn.page().draw(DRAWN);
    drawn.page().stop();
    drawn.settle();
    assert!(drawn.space.is_shown("canvas-notice"));
    assert!(!drawn.space.is_shown("canvas-page"));
    assert_eq!(drawn.space.text(PATH), EMPTY);
}

#[gpui::test]
fn a_deleted_canvas_is_not_brought_back(cx: &mut TestAppContext) {
    let mut drawn = Drawn::open(EMPTY, cx);
    let context = drawn.space.context.clone();
    drawn.page().draw(DRAWN);
    drawn.space.cx.run_until_parked();
    std::fs::remove_file(context.absolute(PATH)).unwrap();
    drawn.settle();
    assert!(!context.absolute(PATH).exists());
    assert_eq!(drawn.space.text(COPY), DRAWN);
    assert!(!drawn.is_dirty(PATH));
}

#[gpui::test]
fn without_a_web_view_the_tab_says_where_canvases_open(cx: &mut TestAppContext) {
    let mut space = OpenedSpace::with(&[(PATH, EMPTY)], cx);
    let context = space.context.clone();
    space.cx.update(|_, cx| context.open_file(PATH, cx));
    space.cx.run_until_parked();
    assert!(space.is_shown("canvas-unavailable"));
}

use std::time::Duration;

use gpui::{Modifiers, SharedString, TestAppContext, point, px};

use crate::{
    app::{apply_settings, settings},
    shell::testing::OpenedSpace,
};

const NOTES: &[(&str, &str)] = &[
    ("Hub.md", "[[Near]] and [[Missing]]\n"),
    ("Near.md", "# Near\n\nClose by, and next to [[Far]].\n"),
    ("Far.md", "# Far\n"),
    ("Blank.md", ""),
];
const LONGER_THAN_THE_DELAY: Duration = Duration::from_millis(400);

fn open<'a>(peeks: bool, cx: &'a mut TestAppContext) -> OpenedSpace<'a> {
    let mut space = OpenedSpace::with(NOTES, cx);
    space.wait();
    space.cx.update(|_, cx| {
        let mut stored = settings(cx).clone();
        stored.ui.note_side_peek = peeks;
        apply_settings(stored, cx);
    });
    space
}

fn choose(space: &mut OpenedSpace, path: &str) {
    let (context, path) = (space.context.clone(), path.to_owned());
    space
        .cx
        .update(|_, cx| context.peek_or_open(SharedString::from(path), cx));
    space.wait();
}

fn current(space: &mut OpenedSpace) -> Option<SharedString> {
    let navigation = space.context.navigation.clone();
    space.cx.read(|cx| {
        let location = navigation.read(cx).current();
        location.and_then(|location| location.file().cloned())
    })
}

fn hover_until_shown(space: &mut OpenedSpace) -> bool {
    let screen = space.cx.update(|window, _| window.viewport_size());
    let (columns, rows) = (
        screen.width.as_f32() as i32 / 12,
        screen.height.as_f32() as i32 / 12,
    );
    for row in 0..rows {
        for column in 0..columns {
            let at = point(px(column as f32 * 12.), px(row as f32 * 12.));
            space.cx.simulate_mouse_move(at, None, Modifiers::default());
            space.cx.executor().advance_clock(LONGER_THAN_THE_DELAY);
            space.cx.run_until_parked();
            if space.is_shown("link-card") {
                return true;
            }
        }
    }
    false
}

#[gpui::test]
fn a_note_opens_when_peeking_is_off(cx: &mut TestAppContext) {
    let mut space = open(false, cx);
    choose(&mut space, "Near.md");
    assert!(!space.is_shown("side-peek"));
    assert_eq!(current(&mut space).as_deref(), Some("Near.md"));
}

#[gpui::test]
fn a_note_is_peeked_beside_what_is_open(cx: &mut TestAppContext) {
    let mut space = open(true, cx);
    let context = space.context.clone();
    space.cx.update(|_, cx| context.open_file("Hub.md", cx));
    space.wait();
    choose(&mut space, "Near.md");
    assert!(space.is_shown("side-peek"));
    assert_eq!(current(&mut space).as_deref(), Some("Hub.md"));
    choose(&mut space, "Blank.md");
    assert!(space.is_shown("side-peek"));
    space.cx.simulate_keystrokes("escape");
    space.wait();
    assert!(!space.is_shown("side-peek"));
    assert_eq!(current(&mut space).as_deref(), Some("Hub.md"));
}

#[gpui::test]
fn opening_another_note_closes_the_peek(cx: &mut TestAppContext) {
    let mut space = open(true, cx);
    choose(&mut space, "Near.md");
    assert!(space.is_shown("side-peek"));
    let context = space.context.clone();
    space.cx.update(|_, cx| context.open_file("Far.md", cx));
    space.wait();
    assert!(!space.is_shown("side-peek"));
}

#[gpui::test]
fn resting_on_a_link_shows_the_note_it_leads_to(cx: &mut TestAppContext) {
    let mut space = open(false, cx);
    let context = space.context.clone();
    space.cx.update(|_, cx| context.open_file("Hub.md", cx));
    space.wait();
    assert!(hover_until_shown(&mut space));
    space
        .cx
        .simulate_mouse_move(point(px(1.), px(1.)), None, Modifiers::default());
    space.wait();
    assert!(!space.is_shown("link-card"));
}

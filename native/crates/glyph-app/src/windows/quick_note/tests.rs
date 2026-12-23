use std::time::Duration;

use glyph_core::api::interface_state_load;
use gpui::{TestAppContext, VisualTestContext};

use crate::{
    app::quit,
    commands::Command,
    platform::SystemRequest,
    windows::{WindowRole, open::view_in, quick_note::QuickNote, tests::Opened},
};

const STORED: Duration = Duration::from_secs(1);

fn open(opened: &mut Opened) -> VisualTestContext {
    opened.run(Command::OpenQuickNote);
    opened.until(|cx| crate::windows::open::roles(cx).contains(&WindowRole::QuickNote));
    opened.in_window(&WindowRole::QuickNote)
}

fn notes(opened: &Opened) -> Vec<String> {
    let Ok(folder) = std::fs::read_dir(opened.space.join("Quick Notes")) else {
        return Vec::new();
    };
    folder
        .map(|file| std::fs::read_to_string(file.unwrap().path()).unwrap())
        .collect()
}

fn wait_until(window: &mut VisualTestContext, done: impl Fn(&mut VisualTestContext) -> bool) {
    for _ in 0..500 {
        window.run_until_parked();
        if done(window) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("it did not happen in time");
}

fn is_gone(window: &mut VisualTestContext) -> bool {
    window.update(|window, cx| crate::windows::is_hidden(window.window_handle().window_id(), cx))
}

#[gpui::test]
fn saving_appends_to_todays_note_and_tucks_away(cx: &mut TestAppContext) {
    let mut opened = Opened::with(&[("a.md", "A")], cx);
    for text in ["first", "second"] {
        let mut window = open(&mut opened);
        window.simulate_input(text);
        window.simulate_keystrokes("cmd-enter");
        wait_until(&mut window, is_gone);
    }
    assert_eq!(notes(&opened), ["first\n\nsecond\n"]);
    let state = interface_state_load(&opened.app.core).unwrap();
    assert_eq!(state.quick_note_draft, None);
}

#[gpui::test]
fn text_survives_a_failed_save_and_a_quit(cx: &mut TestAppContext) {
    let mut opened = Opened::with(&[("a.md", "A")], cx);
    std::fs::write(opened.space.join("Quick Notes"), "not a folder").unwrap();
    let mut window = open(&mut opened);
    window.simulate_input("keep me");
    window.simulate_keystrokes("cmd-enter");
    wait_until(&mut window, |window| {
        window.debug_bounds("quick-note-error").is_some()
    });
    assert!(!is_gone(&mut window));
    window.update(|_, cx| quit(cx));
    window.run_until_parked();
    let state = interface_state_load(&opened.app.core).unwrap();
    assert_eq!(state.quick_note_draft.unwrap().note.trim(), "keep me");
}

#[gpui::test]
fn a_missing_space_folder_is_not_made_again(cx: &mut TestAppContext) {
    let mut opened = Opened::with(&[("a.md", "A")], cx);
    let mut window = open(&mut opened);
    let moved = opened.space.with_file_name("moved");
    std::fs::rename(&opened.space, &moved).unwrap();
    window.simulate_input("keep me");
    window.simulate_keystrokes("cmd-enter");
    wait_until(&mut window, |window| {
        window.debug_bounds("quick-note-error").is_some()
    });
    assert!(!opened.space.exists());
    std::fs::rename(&moved, &opened.space).unwrap();
    window.simulate_keystrokes("cmd-enter");
    wait_until(&mut window, is_gone);
    assert_eq!(notes(&opened), ["keep me\n"]);
}

#[gpui::test]
fn a_task_is_added_with_its_date_and_the_draft_is_kept_until_then(cx: &mut TestAppContext) {
    let mut opened = Opened::with(&[("a.md", "A")], cx);
    let mut window = open(&mut opened);
    window.simulate_keystrokes("cmd-2");
    window.simulate_input("Call Ada !!");
    window.executor().advance_clock(STORED);
    window.run_until_parked();
    let draft = || {
        let state = interface_state_load(&opened.app.core).unwrap();
        state.quick_note_draft
    };
    wait_until(&mut window, |_| {
        draft().is_some_and(|draft| draft.task == "Call Ada !!")
    });
    window.simulate_keystrokes("enter");
    wait_until(&mut window, |_| !notes(&opened).is_empty());
    let written = notes(&opened);
    assert!(written[0].contains("- [ ] Call Ada"), "{written:?}");
    assert!(!is_gone(&mut window));
}

#[gpui::test]
fn without_a_space_the_text_stays(cx: &mut TestAppContext) {
    let mut opened = Opened::with(&[("a.md", "A")], cx);
    opened.run(Command::CloseSpace);
    opened.until(|cx| crate::shell::main_context(cx).is_none());
    let mut window = open(&mut opened);
    window.simulate_input("keep me");
    window.simulate_keystrokes("cmd-enter");
    window.run_until_parked();
    assert!(window.debug_bounds("quick-note-error").is_some());
    window.simulate_keystrokes("escape");
    window.run_until_parked();
    assert!(is_gone(&mut window));
    opened.ask(SystemRequest::Quit);
    let state = interface_state_load(&opened.app.core).unwrap();
    assert_eq!(state.quick_note_draft.unwrap().note.trim(), "keep me");
}

#[gpui::test]
fn the_counts_follow_every_letter(cx: &mut TestAppContext) {
    let mut opened = Opened::with(&[("a.md", "A")], cx);
    let mut window = open(&mut opened);
    let counts = |window: &mut VisualTestContext| {
        window.update(|window, cx| {
            let root = window.root::<gpui_base::Root>().unwrap().unwrap();
            let note = view_in::<QuickNote>(&root.into(), cx).unwrap();
            let note = note.read(cx);
            (note.words, note.characters)
        })
    };
    for (letter, expected) in [("a", (1, 1)), ("b", (1, 2)), (" ", (1, 2)), ("c", (2, 4))] {
        window.simulate_input(letter);
        window.run_until_parked();
        assert_eq!(counts(&mut window), expected);
    }
}

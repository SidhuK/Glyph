use std::path::PathBuf;

use glyph_core::api::space_close;
use gpui::TestAppContext;

use crate::{
    commands::{Command, unhandled_commands},
    editor::open_note,
    export::Source,
    shell::{testing::OpenedSpace, tests::run},
};

fn open<'a>(cx: &'a mut TestAppContext) -> OpenedSpace<'a> {
    let space = OpenedSpace::with(&[("Notes/Trip.md", "# Saved\n")], cx);
    let context = space.context.clone();
    space
        .cx
        .update(|_, cx| context.open_file("Notes/Trip.md", cx));
    space.cx.run_until_parked();
    space
}

fn choose(space: &mut OpenedSpace<'_>, name: Option<&str>) -> bool {
    let chosen: Option<PathBuf> = name.map(|name| space.context.absolute(name));
    let asked = space.cx.did_prompt_for_new_path();
    if asked {
        space.cx.simulate_new_path_selection(|_| chosen);
        space.cx.run_until_parked();
    }
    asked
}

fn is_word_file(space: &OpenedSpace<'_>, name: &str) -> bool {
    std::fs::read(space.context.absolute(name)).is_ok_and(|bytes| bytes.starts_with(b"PK"))
}

#[gpui::test]
fn both_commands_are_handled_and_need_a_note(cx: &mut TestAppContext) {
    let space = OpenedSpace::with(&[("a.md", "a")], cx);
    let missing = space.cx.update(|_, cx| unhandled_commands(cx));
    assert!(!missing.contains(&Command::PrintNote));
    assert!(!missing.contains(&Command::ExportNoteDocx));
    run(Command::ExportNoteDocx, space.cx);
    assert!(!space.cx.did_prompt_for_new_path());
}

#[gpui::test]
fn a_note_is_saved_as_a_word_file(cx: &mut TestAppContext) {
    let mut space = open(cx);
    run(Command::ExportNoteDocx, space.cx);
    assert!(choose(&mut space, Some("Trip.docx")));
    assert!(is_word_file(&space, "Trip.docx"));
}

#[gpui::test]
fn a_name_without_the_ending_is_completed_and_never_replaces_unasked(cx: &mut TestAppContext) {
    let mut space = open(cx);
    std::fs::write(space.context.absolute("v1.2.docx"), "mine").unwrap();
    run(Command::ExportNoteDocx, space.cx);
    assert!(choose(&mut space, Some("v1.2")));
    assert_eq!(space.text("v1.2.docx"), "mine");
    assert!(choose(&mut space, None));
    assert_eq!(space.text("v1.2.docx"), "mine");
    run(Command::ExportNoteDocx, space.cx);
    assert!(choose(&mut space, Some("v1.3")));
    assert!(is_word_file(&space, "v1.3.docx"));
}

#[gpui::test]
fn the_text_on_the_screen_is_exported_before_it_is_saved(cx: &mut TestAppContext) {
    let space = open(cx);
    let context = space.context.clone();
    let note = space.cx.update(|_, cx| open_note(&context, cx)).unwrap();
    note.update_in(space.cx, |note, window, cx| note.focus_text(window, cx));
    space.cx.run_until_parked();
    space.cx.simulate_keystrokes("cmd-down");
    space.cx.simulate_input(" and typed");
    let path = "Notes/Trip.md";
    let source = space
        .cx
        .update(|_, cx| Source::of(path.into(), &context, cx));
    assert_eq!(
        source.unwrap().shown_text.as_deref(),
        Some("# Saved and typed\n")
    );
    assert_eq!(space.text(path), "# Saved\n");
}

#[gpui::test]
fn a_changed_space_stops_the_export(cx: &mut TestAppContext) {
    let mut space = open(cx);
    run(Command::ExportNoteDocx, space.cx);
    let window = space.context.window.clone();
    space_close(&space.app.core, &window).unwrap();
    assert!(choose(&mut space, Some("Trip.docx")));
    assert!(!space.context.absolute("Trip.docx").exists());
}

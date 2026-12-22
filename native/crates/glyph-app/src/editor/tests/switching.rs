use std::{
    fs,
    path::{Path, PathBuf},
};

use glyph_core::api::SpaceEntry;
use gpui::{Entity, TestAppContext, VisualTestContext};
use tempfile::TempDir;

use crate::{
    app::testing::{TestApp, write},
    commands::Command,
    editor::{NoteEditor, file::open_note},
    shell::{
        Shell, ShellContext,
        tests::{open_shell, run},
    },
};

const FIRST: &str = "---\r\na: 1\r\n---\r\n\r\nFirst  \r\n* [ ] task\r\n";

fn enter(folder: &Path, shell: &Entity<Shell>, cx: &mut VisualTestContext) -> ShellContext {
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.enter_space(folder, SpaceEntry::Open, window, cx);
        });
    });
    cx.run_until_parked();
    shell
        .read_with(cx, |shell, _| shell.context().cloned())
        .expect("the space opened")
}

struct Typing {
    folder: PathBuf,
    context: ShellContext,
    note: Entity<NoteEditor>,
}

fn type_into_a_note(app: &TestApp, shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Typing {
    let folder = app.space(&[("a.md", FIRST), ("b.md", "Second\n")]);
    let context = enter(&folder, shell, cx);
    cx.update(|_, cx| context.open_file("a.md", cx));
    cx.run_until_parked();
    let note = cx
        .update(|_, cx| open_note(&context, cx))
        .expect("the note opened");
    note.update_in(cx, |note, window, cx| note.focus_text(window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("cmd-down");
    cx.simulate_input(" more");
    Typing {
        folder,
        context,
        note,
    }
}

fn edited() -> String {
    FIRST.replace("task", "task more")
}

fn on_disk(folder: &Path) -> String {
    fs::read_to_string(folder.join("a.md")).expect("the note is a file")
}

#[gpui::test]
fn entering_another_space_first_writes_unsaved_edits(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let typing = type_into_a_note(&app, &shell, cx);
    assert_eq!(on_disk(&typing.folder), FIRST);
    let other = TempDir::new().expect("a temporary folder");
    write(&other.path().join("a.md"), "Other\n");
    enter(other.path(), &shell, cx);
    assert_eq!(on_disk(&typing.folder), edited());
    assert_eq!(on_disk(other.path()), "Other\n");
}

#[gpui::test]
fn a_note_changed_outside_keeps_its_space_open(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let typing = type_into_a_note(&app, &shell, cx);
    fs::write(typing.folder.join("a.md"), "Theirs\n").expect("the space is writable");
    let other = TempDir::new().expect("a temporary folder");
    write(&other.path().join("a.md"), "Other\n");
    let context = enter(other.path(), &shell, cx);
    assert!(context.navigation == typing.context.navigation);
    assert_eq!(on_disk(&typing.folder), "Theirs\n");
    let text = typing
        .note
        .read_with(cx, |note, cx| note.session().read(cx).text());
    assert_eq!(text, Ok(edited()));
}

#[gpui::test]
fn opening_another_note_in_the_tab_writes_unsaved_edits(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let typing = type_into_a_note(&app, &shell, cx);
    cx.update(|_, cx| typing.context.open_file("b.md", cx));
    cx.run_until_parked();
    let kept = typing.note.downgrade();
    drop(typing.note);
    run(Command::CloseActiveTab, cx);
    assert!(kept.upgrade().is_none());
    crate::editor::session::closing::finish();
    assert_eq!(on_disk(&typing.folder), edited());
}

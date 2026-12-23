use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use gpui::{Entity, TestAppContext, VisualTestContext};
use tempfile::TempDir;

use super::enter;
use crate::{
    app::testing::{TestApp, write},
    commands::Command,
    editor::{NoteEditor, file::open_note, session::closing::Unwritten},
    shell::{
        Shell, ShellContext,
        tests::{open_shell, run},
    },
};

pub(super) const FIRST: &str = "---\r\na: 1\r\n---\r\n\r\nFirst  \r\n* [ ] task\r\n";

pub(super) struct Typing {
    pub(super) folder: PathBuf,
    pub(super) context: ShellContext,
    pub(super) note: Entity<NoteEditor>,
}

pub(super) fn type_into_a_note(
    app: &TestApp,
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
) -> Typing {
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

pub(super) fn edited() -> String {
    FIRST.replace("task", "task more")
}

pub(super) fn names(folder: &Path) -> Vec<String> {
    let files = fs::read_dir(folder).expect("a folder").flatten();
    let mut names: Vec<_> = files
        .map(|file| file.file_name().to_string_lossy().into_owned())
        .filter(|name| !name.starts_with('.'))
        .collect();
    names.sort();
    names
}

pub(super) fn on_disk(folder: &Path) -> String {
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
    cx.update(|_, cx| Unwritten::of(cx).finish());
    assert_eq!(on_disk(&typing.folder), edited());
}

#[gpui::test]
fn deleting_a_note_first_writes_unsaved_edits(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let typing = type_into_a_note(&app, &shell, cx);
    let context = typing.context.clone();
    drop(typing.note);
    cx.update(|window, cx| context.delete_now("a.md".into(), false, window, cx));
    cx.run_until_parked();
    cx.update(|_, cx| Unwritten::of(cx).finish());
    assert_eq!(names(&typing.folder), ["b.md"]);
}

#[gpui::test]
fn a_note_deleted_outside_is_written_again_with_its_edits(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let typing = type_into_a_note(&app, &shell, cx);
    fs::remove_file(typing.folder.join("a.md")).expect("the space is writable");
    let deadline = Instant::now() + Duration::from_secs(5);
    while !typing.folder.join("a.md").exists() {
        assert!(Instant::now() < deadline, "the edits were not written");
        std::thread::sleep(Duration::from_millis(20));
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
    }
    assert_eq!(on_disk(&typing.folder), edited());
    let is_dirty = typing.note.read_with(cx, |note, cx| {
        let session = note.session().read(cx);
        session.is_dirty()
    });
    assert!(!is_dirty);
}

use std::{fs, path::PathBuf};

use gpui::{Modifiers, TestAppContext, VisualTestContext};
use gpui_component::WindowExt as _;
use tempfile::TempDir;

use super::{
    enter,
    switching::{Typing, edited, names, on_disk, type_into_a_note},
};
use crate::{
    app::{self, core, testing::write},
    commands::Command,
    editor::session::closing::Unwritten,
    shell::{
        ShellContext,
        tests::{open_files, open_shell, paths, run},
    },
};

const KEPT_COPY: &str = "a (unsaved edits).md";

fn make_saving_impossible(typing: &Typing) {
    let note = typing.folder.join("a.md");
    fs::remove_file(&note).expect("the note is a file");
    fs::create_dir(&note).expect("the space is writable");
}

fn click(selector: &'static str, cx: &mut VisualTestContext) {
    cx.run_until_parked();
    let bounds = cx.debug_bounds(selector).expect("the dialog is shown");
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
}

fn is_asking(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| window.has_active_dialog(cx))
}

fn held_text(typing: &Typing, cx: &mut VisualTestContext) -> Result<String, String> {
    let note = &typing.note;
    note.read_with(cx, |note, cx| note.session().read(cx).text())
}

#[gpui::test]
fn a_tab_that_cannot_be_saved_stays_until_the_user_decides(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let typing = type_into_a_note(&app, &shell, cx);
    make_saving_impossible(&typing);
    run(Command::CloseActiveTab, cx);
    click("unsaved-cancel", cx);
    assert!(!is_asking(cx));
    assert_eq!(paths(&typing.context, cx), ["a.md"]);
    assert_eq!(held_text(&typing, cx), Ok(edited()));
    run(Command::CloseActiveTab, cx);
    click("unsaved-discard", cx);
    assert!(paths(&typing.context, cx).iter().all(|path| path == "-"));
    drop(typing.note);
    cx.update(|_, cx| Unwritten::of(cx).finish());
    assert_eq!(names(&typing.folder), ["a.md", "b.md"]);
}

#[gpui::test]
fn trying_again_saves_once_the_disk_is_fine(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let typing = type_into_a_note(&app, &shell, cx);
    make_saving_impossible(&typing);
    run(Command::CloseActiveTab, cx);
    click("unsaved-again", cx);
    assert!(is_asking(cx));
    fs::remove_dir(typing.folder.join("a.md")).expect("the folder is empty");
    write(&typing.folder.join("a.md"), super::switching::FIRST);
    click("unsaved-again", cx);
    assert!(!is_asking(cx));
    assert_eq!(on_disk(&typing.folder), edited());
}

#[gpui::test]
fn a_copy_is_written_where_the_user_picks(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let typing = type_into_a_note(&app, &shell, cx);
    make_saving_impossible(&typing);
    run(Command::CloseActiveTab, cx);
    click("unsaved-copy", cx);
    cx.simulate_new_path_selection(|_| None);
    cx.run_until_parked();
    assert!(is_asking(cx));
    let other = TempDir::new().expect("a temporary folder");
    let picked: PathBuf = other.path().join("kept.md");
    click("unsaved-copy", cx);
    let chosen = picked.clone();
    cx.simulate_new_path_selection(|_| Some(chosen));
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(picked).ok(), Some(edited()));
    assert!(paths(&typing.context, cx).iter().all(|path| path == "-"));
}

#[gpui::test]
fn another_note_in_the_tab_never_drops_unsaved_text(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let mut typing = type_into_a_note(&app, &shell, cx);
    make_saving_impossible(&typing);
    cx.update(|_, cx| typing.context.open_file("b.md", cx));
    cx.run_until_parked();
    let kept = typing.note.downgrade();
    typing.note = kept.upgrade().expect("the note is still held");
    let held = typing.note.downgrade();
    drop(typing.note);
    assert!(held.upgrade().is_some());
    cx.update(|_, cx| Unwritten::of(cx).finish());
    assert_eq!(names(&typing.folder), ["a.md", "b.md"]);
    cx.update(|_, cx| app::quit(cx));
    click("unsaved-copy", cx);
    cx.simulate_new_path_selection(|folder| Some(folder.join(KEPT_COPY)));
    cx.run_until_parked();
    let copy = fs::read_to_string(typing.folder.join(KEPT_COPY));
    assert_eq!(copy.ok(), Some(edited()));
}

#[gpui::test]
fn another_space_waits_for_the_answer(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let typing = type_into_a_note(&app, &shell, cx);
    fs::write(typing.folder.join("a.md"), "Theirs\n").expect("the space is writable");
    let other = TempDir::new().expect("a temporary folder");
    write(&other.path().join("a.md"), "Other\n");
    let context = enter(other.path(), &shell, cx);
    assert!(context.navigation == typing.context.navigation);
    click("unsaved-discard", cx);
    let context = shell.read_with(cx, |shell, _| shell.context().cloned());
    let context = context.expect("a space is open");
    assert!(context.navigation != typing.context.navigation);
    drop(typing.note);
    cx.update(|_, cx| Unwritten::of(cx).finish());
    assert_eq!(on_disk(&typing.folder), "Theirs\n");
}

#[gpui::test]
fn the_assistant_waits_until_open_notes_are_saved(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let typing = type_into_a_note(&app, &shell, cx);
    let core = cx.update(|_, cx| core(cx).clone());
    let asking = core.clone();
    let saved = core.spawn(async move { asking.save_open_edits().await });
    while !saved.is_finished() {
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let saved = futures::executor::block_on(saved);
    assert_eq!(saved.expect("no panic"), Ok(()));
    assert_eq!(on_disk(&typing.folder), edited());
}

fn type_a_name(context: &ShellContext, name: &str, cx: &mut VisualTestContext) {
    cx.update(|_, cx| context.open_file("a.md", cx));
    cx.run_until_parked();
    run(Command::ToggleNoteInfoSidebar, cx);
    click("add-property", cx);
    cx.simulate_input(name);
}

#[gpui::test]
fn a_property_name_still_being_typed_is_kept(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let files = [("a.md", "Body\n"), ("b.md", "Second\n")];
    let leaving: [fn(&ShellContext, &mut VisualTestContext); 3] = [
        |_, cx| run(Command::CloseActiveTab, cx),
        |context, cx| cx.update(|_, cx| context.open_file("b.md", cx)),
        |_, cx| cx.update(|_, cx| app::quit(cx)),
    ];
    for leave in leaving {
        let context = open_files(&files, &app, &shell, cx);
        type_a_name(&context, "status", cx);
        leave(&context, cx);
        cx.run_until_parked();
        cx.update(|_, cx| Unwritten::of(cx).finish());
        let text = fs::read_to_string(context.absolute("a.md"));
        assert_eq!(text.ok().as_deref(), Some("---\nstatus: ''\n---\nBody\n"));
        run(Command::ToggleNoteInfoSidebar, cx);
    }
}

#[gpui::test]
fn properties_never_make_a_second_block(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let unclosed = "---\ntitle: A\n\nBody\n";
    let context = open_files(&[("a.md", unclosed)], &app, &shell, cx);
    type_a_name(&context, "status", cx);
    run(Command::CloseActiveTab, cx);
    cx.update(|_, cx| Unwritten::of(cx).finish());
    let text = fs::read_to_string(context.absolute("a.md"));
    assert_eq!(text.ok().as_deref(), Some(unclosed));
}

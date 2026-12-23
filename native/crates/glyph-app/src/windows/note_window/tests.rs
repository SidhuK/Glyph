use std::time::Duration;

use glyph_core::{api::file_tree_rename, windows::MAIN_WINDOW_LABEL};
use gpui::{App, TestAppContext, VisualTestContext};

use crate::{
    app::{quit, testing::write},
    commands::Command,
    platform::SystemRequest,
    shell::note_window_opener,
    windows::{WindowRole, open::roles, tests::Opened},
};

const AUTOSAVE: Duration = Duration::from_secs(1);

fn note_role(cx: &App) -> Option<WindowRole> {
    let is_note = |role: &WindowRole| matches!(role, WindowRole::Note(_));
    roles(cx).into_iter().find(is_note)
}

fn open_file(
    name: &str,
    text: &str,
    opened: &mut Opened,
) -> (std::path::PathBuf, VisualTestContext) {
    let path = opened.space.parent().unwrap().join(name);
    write(&path, text);
    let address = url::Url::from_file_path(&path).unwrap().to_string();
    opened.ask(SystemRequest::Open(vec![address]));
    opened.until(|cx| note_role(cx).is_some());
    let role = opened.cx.update(|_, cx| note_role(cx)).unwrap();
    let window = opened.in_window(&role);
    window.executor().advance_clock(Duration::from_millis(300));
    window.run_until_parked();
    (path, window)
}

#[gpui::test]
fn a_file_outside_the_space_is_saved_where_it_is(cx: &mut TestAppContext) {
    let mut opened = Opened::with(&[("a.md", "A")], cx);
    let (path, mut window) = open_file("outside.md", "text", &mut opened);
    window.simulate_input("New ");
    window.executor().advance_clock(AUTOSAVE);
    window.run_until_parked();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "New text");
    let address = url::Url::from_file_path(&path).unwrap().to_string();
    opened.ask(SystemRequest::Open(vec![address]));
    assert_eq!(opened.cx.update(|_, cx| roles(cx).len()), 2);
}

#[gpui::test]
fn a_read_only_file_refuses_typing(cx: &mut TestAppContext) {
    let mut opened = Opened::with(&[("a.md", "A")], cx);
    let path = opened.space.parent().unwrap().join("locked.md");
    write(&path, "text");
    let mut permissions = std::fs::metadata(&path).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&path, permissions).unwrap();
    let address = url::Url::from_file_path(&path).unwrap().to_string();
    opened.ask(SystemRequest::Open(vec![address]));
    opened.until(|cx| note_role(cx).is_some());
    let role = opened.cx.update(|_, cx| note_role(cx)).unwrap();
    let mut window = opened.in_window(&role);
    window.simulate_input("lost");
    window.executor().advance_clock(AUTOSAVE);
    window.run_until_parked();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "text");
    assert!(window.debug_bounds("note-window-error").is_none());
}

#[gpui::test]
fn a_failed_save_keeps_the_window_and_stops_quitting(cx: &mut TestAppContext) {
    let mut opened = Opened::with(&[("a.md", "A")], cx);
    let (path, mut window) = open_file("outside.md", "text", &mut opened);
    window.simulate_input("Mine ");
    write(&path, "theirs, longer");
    let role = window.update(|_, cx| note_role(cx)).unwrap();
    window.update(crate::windows::close_window);
    window.run_until_parked();
    assert!(opened.window(&role).is_some());
    window.update(|_, cx| quit(cx));
    window.run_until_parked();
    assert!(opened.window(&role).is_some());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "theirs, longer");
}

#[gpui::test]
fn a_note_window_follows_its_note_and_its_space(cx: &mut TestAppContext) {
    let mut opened = Opened::with(&[("a.md", "text"), ("b/c.md", "")], cx);
    let context = opened.context();
    opened.cx.update(|window, cx| {
        let open = note_window_opener(cx).unwrap();
        open(&context, "a.md", window, cx);
    });
    opened.until(|cx| note_role(cx).is_some());
    let role = opened.cx.update(|_, cx| note_role(cx)).unwrap();
    let mut window = opened.in_window(&role);
    file_tree_rename(&opened.app.core, MAIN_WINDOW_LABEL, "a.md", "moved.md").unwrap();
    let before = role.clone();
    opened.until(|cx| note_role(cx).is_some_and(|role| role != before));
    window.simulate_input("New ");
    opened.run(Command::CloseSpace);
    opened.until(|cx| crate::shell::main_context(cx).is_none());
    window.executor().advance_clock(AUTOSAVE);
    window.run_until_parked();
    assert_eq!(opened.read("moved.md"), "New text");
    assert!(!opened.space.join("a.md").exists());
}

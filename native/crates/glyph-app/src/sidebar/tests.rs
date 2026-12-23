use glyph_core::{
    api::{recent_files_list, setting_write},
    settings::app_settings,
    tag_refactor::presentation::TagRefactorAction,
};
use gpui::{
    Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px, size,
};

use crate::{
    app::testing::TestApp,
    shell::{
        ShellContext,
        tests::{open_files, open_shell, paths},
    },
    sidebar::SidebarView,
};

const FILES: &[(&str, &str)] = &[
    ("Archive/old.md", ""),
    ("Work/plan.md", "---\ntags: [work]\n---\nSee [[Welcome]]"),
    ("Welcome.md", "Read [[Work/plan]] #work"),
];

fn start(cx: &mut TestAppContext) -> (TestApp, ShellContext, &mut VisualTestContext) {
    let (app, shell, cx) = open_shell(cx);
    setting_write(&app.core, &app_settings::FOLIO_MODE, &false).unwrap();
    cx.run_until_parked();
    let context = open_files(FILES, &app, &shell, cx);
    (app, context, cx)
}

fn row(selector: &'static str, cx: &mut VisualTestContext) -> Point<Pixels> {
    cx.debug_bounds(selector).unwrap().center()
}

fn click(selector: &'static str, cx: &mut VisualTestContext) {
    let position = row(selector, cx);
    cx.simulate_click(position, Modifiers::default());
    cx.run_until_parked();
}

fn drag(from: &'static str, to: &'static str, cx: &mut VisualTestContext) {
    let (start, end) = (row(from, cx), row(to, cx));
    let held = Some(MouseButton::Left);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(start + point(px(0.), px(6.)), held, Modifiers::default());
    cx.simulate_mouse_move(end, held, Modifiers::default());
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

fn read(context: &ShellContext, path: &str) -> String {
    std::fs::read_to_string(context.absolute(path)).unwrap()
}

#[gpui::test]
fn rows_open_folders_and_files(cx: &mut TestAppContext) {
    let (app, context, cx) = start(cx);
    assert!(cx.debug_bounds("tree-row:Work/plan.md").is_none());
    click("tree-row:Work", cx);
    click("tree-row:Work/plan.md", cx);
    assert_eq!(paths(&context, cx), ["Work/plan.md"]);
    assert_eq!(recent_files_list(&app.core)[0].path, "Work/plan.md");
    click("tree-row:Work", cx);
    assert!(cx.debug_bounds("tree-row:Work/plan.md").is_none());
}

#[gpui::test]
fn a_dragged_note_moves_with_its_tab_and_links(cx: &mut TestAppContext) {
    let (_app, context, cx) = start(cx);
    click("tree-row:Work", cx);
    click("tree-row:Work/plan.md", cx);
    drag("tree-row:Work/plan.md", "tree-row:Archive", cx);
    assert!(context.absolute("Archive/plan.md").exists());
    assert!(!context.absolute("Work/plan.md").exists());
    assert_eq!(paths(&context, cx), ["Archive/plan.md"]);
    assert!(read(&context, "Welcome.md").contains("[[Archive/plan]]"));
}

#[gpui::test]
fn a_folder_cannot_be_dropped_into_itself(cx: &mut TestAppContext) {
    let (_app, context, cx) = start(cx);
    drag("tree-row:Work", "tree-row:Work", cx);
    assert!(context.absolute("Work/plan.md").exists());
}

#[gpui::test]
fn copies_are_named_at_once_and_escape_keeps_the_name(cx: &mut TestAppContext) {
    let (_app, context, cx) = start(cx);
    cx.update(|window, cx| context.duplicate_file("Welcome.md", window, cx));
    cx.run_until_parked();
    let is_naming = |cx: &mut VisualTestContext| {
        let files = &context.files;
        files.read_with(cx, |files, _| files.renaming().is_some())
    };
    assert!(is_naming(cx));
    cx.simulate_input("Other");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!is_naming(cx));
    assert!(context.absolute("Welcome Copy.md").exists());
    assert!(!context.absolute("Other.md").exists());
}

#[gpui::test]
fn a_file_is_only_deleted_after_the_answer(cx: &mut TestAppContext) {
    let (_app, context, cx) = start(cx);
    cx.update(|window, cx| context.delete_path("Welcome.md", false, window, cx));
    cx.run_until_parked();
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert!(context.absolute("Welcome.md").exists());
}

#[gpui::test]
fn a_renamed_tag_changes_notes_after_two_answers(cx: &mut TestAppContext) {
    let (_app, context, cx) = start(cx);
    cx.update(|window, cx| {
        context.refactor_tag(TagRefactorAction::Rename, "#work", window, cx);
    });
    cx.run_until_parked();
    cx.simulate_input("job");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(read(&context, "Work/plan.md").contains("work"));
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Rename");
    cx.run_until_parked();
    assert!(read(&context, "Work/plan.md").contains("tags: [job]"));
    assert!(read(&context, "Welcome.md").contains("#job"));
}

#[gpui::test]
fn all_folders_open_and_close_together(cx: &mut TestAppContext) {
    let (_app, context, cx) = start(cx);
    cx.update(|_, cx| context.files.update(cx, |files, cx| files.expand_all(cx)));
    cx.run_until_parked();
    assert!(cx.debug_bounds("tree-row:Work/plan.md").is_some());
    cx.update(|_, cx| context.files.update(cx, |files, cx| files.collapse_all(cx)));
    cx.run_until_parked();
    assert!(cx.debug_bounds("tree-row:Work/plan.md").is_none());
}

#[gpui::test]
fn a_long_tag_list_scrolls_instead_of_squeezing_its_rows(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let tags: Vec<_> = (0..200).map(|tag| format!("#tag{tag:03}")).collect();
    let context = open_files(&[("Tags.md", &tags.join(" "))], &app, &shell, cx);
    cx.update(|_, cx| context.show_sidebar_view(SidebarView::Tags, cx));
    cx.run_until_parked();
    let first = row("list-row:#tag000", cx);
    let second = row("list-row:#tag001", cx);
    assert!(second.y - first.y >= px(28.));
}

#[gpui::test]
fn revealing_a_folder_scrolls_a_low_sidebar_to_the_files(cx: &mut TestAppContext) {
    let (_app, context, cx) = start(cx);
    let height = px(260.);
    cx.simulate_resize(size(px(1200.), height));
    cx.run_until_parked();
    assert!(row("tree-row:Work", cx).y > height);
    cx.update(|_, cx| {
        let sidebar = context.sidebar.clone();
        sidebar.update(cx, |sidebar, cx| sidebar.reveal("Work".into(), cx));
    });
    cx.run_until_parked();
    assert!(row("tree-row:Work", cx).y < height);
}

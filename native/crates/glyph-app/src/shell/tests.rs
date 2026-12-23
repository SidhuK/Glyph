use glyph_core::api::{SpaceEntry, registered_spaces_list, setting_write};
use glyph_core::{
    settings::{app_settings, editor_settings},
    workspace::workspace_session_load,
};
use gpui::{
    AppContext as _, Entity, Modifiers, MouseButton, Pixels, Point, Task, TestAppContext,
    VisualTestContext, point, px, size,
};
use gpui_base::Root;

use super::{Location, Section, Shell, ShellContext, shell_in};
use crate::{
    app::testing::TestApp,
    commands::{Command, dispatch, unhandled_commands},
};

pub(crate) fn open_shell(
    cx: &mut TestAppContext,
) -> (TestApp, Entity<Shell>, &mut VisualTestContext) {
    let app = TestApp::start(cx);
    let (_, cx) = cx.add_window_view(|window, cx| {
        let shell = cx.new(|cx| Shell::new(window, cx));
        Root::new(shell, window, cx)
    });
    cx.simulate_resize(size(px(1200.), px(800.)));
    cx.update(|window, _| window.activate_window());
    cx.simulate_accessibility_activation();
    cx.run_until_parked();
    let shell = cx.update(|window, cx| shell_in(window, cx)).unwrap();
    (app, shell, cx)
}

fn open_space(app: &TestApp, shell: &Entity<Shell>, cx: &mut VisualTestContext) -> ShellContext {
    open_files(&[("a/b.md", "Hello"), ("c.md", "World")], app, shell, cx)
}

pub(crate) fn open_files(
    files: &[(&str, &str)],
    app: &TestApp,
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
) -> ShellContext {
    let folder = app.space(files);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.enter_space(&folder, SpaceEntry::Open, window, cx)
        })
    });
    cx.run_until_parked();
    shell
        .read_with(cx, |shell, _| shell.context().cloned())
        .unwrap()
}

pub(crate) fn run(command: Command, cx: &mut VisualTestContext) {
    cx.update(|_, cx| dispatch(command, cx)).unwrap();
    cx.run_until_parked();
}

pub(crate) fn paths(context: &ShellContext, cx: &mut VisualTestContext) -> Vec<String> {
    context.navigation.read_with(cx, |navigation, _| {
        let tabs = navigation.tabs().tabs().iter();
        tabs.map(|tab| tab.content.target().unwrap_or("-").to_owned())
            .collect()
    })
}

#[gpui::test]
fn tab_commands_follow_the_focused_pane(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let context = open_space(&app, &shell, cx);
    cx.update(|_, cx| context.open_file("a/b.md", cx));
    run(Command::NewTab, cx);
    cx.update(|_, cx| context.open_file("c.md", cx));
    assert_eq!(paths(&context, cx), ["a/b.md", "c.md"]);
    run(Command::ActivateTab1, cx);
    let current = |cx: &mut VisualTestContext| cx.update(|_, cx| context.open_path(cx));
    assert_eq!(current(cx).as_deref(), Some("a/b.md"));
    run(Command::SplitEditorRight, cx);
    let panes = context
        .navigation
        .read_with(cx, |navigation, _| navigation.tabs().panes().len());
    assert_eq!(panes, 2);
    assert_eq!(current(cx), None);
    run(Command::CloseActiveTab, cx);
    assert_eq!(paths(&context, cx), ["a/b.md", "c.md"]);
    cx.update(|_, cx| context.open_file("a/b.md", cx));
    run(Command::TogglePinActiveTab, cx);
    run(Command::CloseActiveTab, cx);
    run(Command::CloseAllTabs, cx);
    assert_eq!(paths(&context, cx), ["a/b.md"]);
}

#[gpui::test]
fn the_title_renames_the_open_note(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let context = open_space(&app, &shell, cx);
    cx.update(|_, cx| context.open_file("a/b.md", cx));
    cx.run_until_parked();
    let panes = shell
        .read_with(cx, |shell, _| shell.panes().cloned())
        .unwrap();
    cx.update(|window, cx| {
        panes.update(cx, |panes, cx| {
            panes.edit_title("a/b.md".into(), window, cx)
        });
    });
    cx.run_until_parked();
    cx.simulate_input("Goals");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(paths(&context, cx), ["a/Goals.md"]);
    assert!(context.absolute("a/Goals.md").exists());
}

#[gpui::test]
fn new_notes_land_in_the_selected_folder_and_are_named_in_the_tree(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    setting_write(&app.core, &app_settings::FOLIO_MODE, &false).unwrap();
    let context = open_space(&app, &shell, cx);
    cx.update(|_, cx| {
        context
            .files
            .update(cx, |files, cx| files.select_dir(Some("a".into()), cx));
    });
    run(Command::NewNote, cx);
    assert_eq!(paths(&context, cx), ["a/Untitled.md"]);
    let renaming = context
        .files
        .read_with(cx, |files, _| files.renaming().cloned());
    assert_eq!(renaming.unwrap().path, "a/Untitled.md");
    cx.simulate_input("Plan");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(paths(&context, cx), ["a/Plan.md"]);
    assert!(context.absolute("a/Plan.md").exists());
}

#[gpui::test]
fn commands_move_between_sections(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    run(Command::OpenTasks, cx);
    let context = open_space(&app, &shell, cx);
    assert!(
        context
            .navigation
            .read_with(cx, |navigation, _| navigation.current().is_none())
    );
    run(Command::OpenTasks, cx);
    let tasks_shown = |cx: &mut VisualTestContext| {
        context
            .navigation
            .read_with(cx, |navigation, _| navigation.is_at(Section::Tasks))
    };
    assert!(tasks_shown(cx));
    run(Command::OpenDatabases, cx);
    assert!(!tasks_shown(cx));
    let first = Location::File("a/b.md".into());
    cx.update(|_, cx| context.open(first.clone(), cx));
    cx.update(|_, cx| context.open(Location::File("c.md".into()), cx));
    run(Command::GoBackNote, cx);
    let current = context
        .navigation
        .read_with(cx, |navigation, _| navigation.current());
    assert_eq!(current, Some(first));
    run(Command::CloseSpace, cx);
    assert!(shell.read_with(cx, |shell, _| shell.context().is_none()));
}

#[gpui::test]
fn the_sidebar_follows_the_command_and_the_window(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let hidden = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| shell.read(cx).layout().read(cx).sidebar_hidden(window, cx))
    };
    assert!(hidden(cx));
    open_space(&app, &shell, cx);
    assert!(!hidden(cx));
    run(Command::ToggleSidebar, cx);
    assert!(hidden(cx));
    run(Command::ToggleSidebar, cx);
    cx.simulate_resize(size(px(700.), px(600.)));
    cx.run_until_parked();
    assert!(hidden(cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    cx.run_until_parked();
    assert!(!hidden(cx));
}

#[gpui::test]
fn zen_mode_hides_an_open_sidebar(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    open_space(&app, &shell, cx);
    let hidden = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| shell.read(cx).layout().read(cx).sidebar_hidden(window, cx))
    };
    assert!(!hidden(cx));
    setting_write(&app.core, &editor_settings::EDITOR_ZEN_MODE, &true).unwrap();
    cx.run_until_parked();
    assert!(hidden(cx));
    setting_write(&app.core, &editor_settings::EDITOR_ZEN_MODE, &false).unwrap();
    cx.run_until_parked();
    assert!(!hidden(cx));
}

#[gpui::test]
fn open_files_are_shown_until_replaced(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let context = open_space(&app, &shell, cx);
    cx.update(|_, cx| context.open(Location::File("a/b.md".into()), cx));
    cx.run_until_parked();
    let current = context
        .navigation
        .read_with(cx, |navigation, _| navigation.current());
    assert_eq!(current, Some(Location::File("a/b.md".into())));
}

#[gpui::test]
fn shell_commands_are_handled(cx: &mut TestAppContext) {
    let (_app, _, cx) = open_shell(cx);
    let missing = cx.update(|_, cx| unhandled_commands(cx));
    for command in [
        Command::OpenSpace,
        Command::CloseSpace,
        Command::ToggleSidebar,
        Command::GoBackNote,
        Command::OpenAllDocs,
        Command::OpenGlyphWebsite,
    ] {
        assert!(!missing.contains(&command), "{}", command.id());
    }
}

#[gpui::test]
fn a_closed_space_leaves_the_list_and_keeps_its_tabs(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    setting_write(&app.core, &app_settings::RESUME_LAST_SESSION, &true).unwrap();
    let context = open_space(&app, &shell, cx);
    assert_eq!(
        registered_spaces_list(&app.core),
        [context.space.to_string()]
    );
    cx.update(|_, cx| context.open(Location::File("c.md".into()), cx));
    run(Command::CloseSpace, cx);
    assert!(registered_spaces_list(&app.core).is_empty());
    let session = workspace_session_load(&app.core, &context.space).unwrap();
    assert_eq!(session.active_tab_target.as_deref(), Some("c.md"));
    let context = open_space(&app, &shell, cx);
    let current = context
        .navigation
        .read_with(cx, |navigation, _| navigation.current());
    assert_eq!(current, Some(Location::File("c.md".into())));
}

#[gpui::test]
fn settings_are_followed_while_the_app_runs(cx: &mut TestAppContext) {
    use crate::theme::ActiveTheme as _;
    let (app, _shell, cx) = open_shell(cx);
    setting_write(&app.core, &app_settings::FONT_SIZE, &19).unwrap();
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert_eq!(cx.theme().settings.ui_font_size, 19.);
    });
}

#[gpui::test]
fn three_clicks_on_the_welcome_icon_bloom(cx: &mut TestAppContext) {
    let (_app, shell, cx) = open_shell(cx);
    let icon = cx.update(|window, _| {
        let viewport = window.viewport_size();
        gpui::point(viewport.width / 2., viewport.height / 2. - px(120.))
    });
    let is_blooming = |cx: &mut VisualTestContext| {
        shell.read_with(cx, |shell, cx| shell.bloom.read(cx).is_blooming())
    };
    for count in 1..=3 {
        assert!(!is_blooming(cx));
        cx.simulate_event(gpui::MouseDownEvent {
            button: gpui::MouseButton::Left,
            position: icon,
            modifiers: gpui::Modifiers::default(),
            click_count: count,
            first_mouse: false,
        });
    }
    assert!(is_blooming(cx));
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    assert!(!is_blooming(cx));
}

#[gpui::test]
fn creating_a_space_prepares_the_folder_and_opens_it(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let folder = app.space(&[]);
    let folder = folder.join("New space");
    std::fs::create_dir(&folder).unwrap();
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.enter_space(&folder, SpaceEntry::Create, window, cx)
        })
    });
    cx.run_until_parked();
    let context = shell.read_with(cx, |shell, _| shell.context().cloned());
    let context = context.unwrap();
    assert_eq!(context.space.as_ref(), folder.to_string_lossy());
    assert!(folder.join(".glyph").is_dir());
    assert_eq!(
        registered_spaces_list(&app.core),
        [context.space.to_string()]
    );
}

#[gpui::test]
fn another_space_replaces_the_open_one(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let first = open_space(&app, &shell, cx);
    cx.update(|_, cx| first.open_file("c.md", cx));
    let second = app.space(&[("Deep/other.md", "")]).join("Deep");
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.enter_space(&second, SpaceEntry::Open, window, cx)
        })
    });
    cx.run_until_parked();
    let context = shell.read_with(cx, |shell, _| shell.context().cloned());
    let context = context.unwrap();
    assert_eq!(context.space.as_ref(), second.to_string_lossy());
    assert!(!paths(&context, cx).contains(&"c.md".to_owned()));
    assert_eq!(registered_spaces_list(&app.core).len(), 2);
}

fn drag_tab(tab: &'static str, to: Point<Pixels>, cx: &mut VisualTestContext) {
    let start = cx.debug_bounds(tab).unwrap().center();
    let held = Some(MouseButton::Left);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(start + point(px(8.), px(0.)), held, Modifiers::default());
    cx.simulate_mouse_move(to, held, Modifiers::default());
    cx.simulate_mouse_move(to - point(px(1.), px(0.)), held, Modifiers::default());
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

#[gpui::test]
fn tabs_are_reordered_and_split_by_dragging(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let context = open_space(&app, &shell, cx);
    cx.update(|_, cx| context.open_file("a/b.md", cx));
    run(Command::NewTab, cx);
    cx.update(|_, cx| context.open_file("c.md", cx));
    cx.run_until_parked();
    let first = cx.debug_bounds("tab:b").unwrap();
    drag_tab("tab:c", first.origin + point(px(6.), px(8.)), cx);
    assert_eq!(paths(&context, cx), ["c.md", "a/b.md"]);
    let pane = cx.debug_bounds("pane:editor-pane-primary").unwrap();
    let right = pane.origin + point(pane.size.width - px(12.), pane.size.height / 2.);
    drag_tab("tab:c", right, cx);
    let panes = context
        .navigation
        .read_with(cx, |navigation, _| navigation.tabs().panes().len());
    assert_eq!(panes, 2);
    assert_eq!(
        cx.update(|_, cx| context.open_path(cx)).as_deref(),
        Some("c.md")
    );
}

#[gpui::test]
fn a_space_stays_open_when_a_note_cannot_be_saved(cx: &mut TestAppContext) {
    let (app, shell, cx) = open_shell(cx);
    let context = open_space(&app, &shell, cx);
    let failing = context
        .saves
        .register(|_| Task::ready(Err("The disk is full".into())));
    let is_open =
        |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.context().is_some());
    run(Command::CloseSpace, cx);
    assert!(is_open(cx));
    cx.simulate_keystrokes("escape");
    drop(failing);
    run(Command::CloseSpace, cx);
    assert!(!is_open(cx));
}

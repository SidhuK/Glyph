use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext, px, size};
use gpui_base::Root;

use super::{Location, Section, Shell, ShellContext, shell_in};
use crate::{
    app::{self, Preferences},
    commands::{Command, dispatch, unhandled_commands},
};

fn open_shell(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
    cx.update(|cx| app::init(Preferences::default(), cx))
        .unwrap();
    let (_, cx) = cx.add_window_view(|window, cx| {
        let shell = cx.new(|cx| Shell::new(window, cx));
        Root::new(shell, window, cx)
    });
    cx.simulate_resize(size(px(1200.), px(800.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let shell = cx.update(|window, cx| shell_in(window, cx)).unwrap();
    (shell, cx)
}

fn open_space(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> ShellContext {
    let folder = std::env::temp_dir();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_space(&folder, window, cx)));
    cx.run_until_parked();
    shell
        .read_with(cx, |shell, _| shell.context().cloned())
        .unwrap()
}

fn run(command: Command, cx: &mut VisualTestContext) {
    cx.update(|_, cx| dispatch(command, cx)).unwrap();
    cx.run_until_parked();
}

#[gpui::test]
fn commands_move_between_sections(cx: &mut TestAppContext) {
    let (shell, cx) = open_shell(cx);
    run(Command::OpenTasks, cx);
    let context = open_space(&shell, cx);
    assert!(
        context
            .navigation
            .read_with(cx, |navigation, _| navigation.current().is_none())
    );
    run(Command::OpenTasks, cx);
    run(Command::OpenDatabases, cx);
    run(Command::GoBackNote, cx);
    let at_tasks = |cx: &mut VisualTestContext| {
        context
            .navigation
            .read_with(cx, |navigation, _| navigation.is_at(Section::Tasks))
    };
    assert!(at_tasks(cx));
    run(Command::CloseSpace, cx);
    assert!(shell.read_with(cx, |shell, _| shell.context().is_none()));
}

#[gpui::test]
fn the_sidebar_follows_the_command_and_the_window(cx: &mut TestAppContext) {
    let (shell, cx) = open_shell(cx);
    let hidden = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| shell.read(cx).layout().read(cx).sidebar_hidden(window))
    };
    assert!(hidden(cx));
    open_space(&shell, cx);
    assert!(!hidden(cx));
    run(Command::ToggleSidebar, cx);
    assert!(hidden(cx));
    run(Command::ToggleSidebar, cx);
    cx.simulate_resize(size(px(700.), px(600.)));
    cx.run_until_parked();
    assert!(hidden(cx));
}

#[gpui::test]
fn open_files_are_shown_until_replaced(cx: &mut TestAppContext) {
    let (shell, cx) = open_shell(cx);
    let context = open_space(&shell, cx);
    cx.update(|_, cx| context.open(Location::File("a/b.md".into()), cx));
    cx.run_until_parked();
    let current = context
        .navigation
        .read_with(cx, |navigation, _| navigation.current().cloned());
    assert_eq!(current, Some(Location::File("a/b.md".into())));
}

#[gpui::test]
fn shell_commands_are_handled(cx: &mut TestAppContext) {
    let (_, cx) = open_shell(cx);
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

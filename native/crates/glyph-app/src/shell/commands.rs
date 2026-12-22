use std::path::Path;

use glyph_core::{
    api::{SpaceEntry, license_bootstrap_status},
    workspace::{SplitEdge, WorkspaceTabs},
};
use gpui::{App, AppContext as _, Window};

use super::{Section, ShellContext, choose_space, open_space, shell_in, show_space_error};
use crate::{
    app::{close_window, core},
    commands::{Command, OpenSpaceAt, register, register_when},
    ui::report_error,
};

const SECTIONS: [(Command, Section); 4] = [
    (Command::OpenAgent, Section::Agent),
    (Command::OpenAllDocs, Section::AllNotes),
    (Command::OpenDatabases, Section::Databases),
    (Command::OpenTasks, Section::Tasks),
];

const LINKS: [(Command, &str); 7] = [
    (Command::OpenGlyphWebsite, "https://glyphformac.com"),
    (
        Command::OpenGlyphChangelog,
        "https://glyphformac.com/changelog",
    ),
    (Command::OpenGlyphPrivacy, "https://glyphformac.com/privacy"),
    (Command::OpenGlyphTerms, "https://glyphformac.com/terms"),
    (Command::OpenGlyphDiscord, "https://discord.gg/cNqrBfFx7D"),
    (Command::OpenGlyphGithub, "https://github.com/SidhuK/Glyph"),
    (Command::OpenGlyphX, "https://x.com/karat_sidhu"),
];

pub(super) fn init(cx: &mut App) {
    register(Command::OpenSpace, cx, |window, cx| {
        choose_space(SpaceEntry::Open, window, cx);
    });
    register(Command::CreateSpace, cx, |window, cx| {
        choose_space(SpaceEntry::Create, window, cx);
    });
    register_for_space(Command::CloseSpace, cx, |_, window, cx| {
        if let Some(shell) = shell_in(window, cx) {
            shell.update(cx, |shell, cx| shell.leave_space(window, cx));
        }
    });
    register_for_space(Command::RevealSpace, cx, |context, _, cx| {
        cx.reveal_path(Path::new(context.space.as_ref()));
    });
    let in_shell = |window: &Window, cx: &App| shell_in(window, cx).is_some();
    register_when(Command::ToggleSidebar, cx, in_shell, |window, cx| {
        if let Some(shell) = shell_in(window, cx) {
            let layout = shell.read(cx).layout().clone();
            layout.update(cx, |layout, cx| layout.toggle_sidebar(window, cx));
        }
    });
    navigation(
        Command::GoBackNote,
        cx,
        WorkspaceTabs::can_go_back,
        |navigation, cx| navigation.go_back(cx),
    );
    navigation(
        Command::GoForwardNote,
        cx,
        WorkspaceTabs::can_go_forward,
        |navigation, cx| navigation.go_forward(cx),
    );
    for (command, section) in SECTIONS {
        register_for_space(command, cx, move |context, _, cx| {
            context.open_section(section, cx)
        });
    }
    tabs(cx);
    for (command, url) in LINKS {
        register(command, cx, move |_, cx| cx.open_url(url));
    }
    register(Command::BuyGlyphLicense, cx, buy_license);
    cx.on_action(|action: &OpenSpaceAt, cx| {
        let path = action.0.clone();
        let window = cx.active_window();
        cx.defer(move |cx| match window {
            Some(window) => {
                let opened = window.update(cx, |_, window, cx| {
                    open_space(Path::new(path.as_ref()), window, cx)
                });
                if let Err(error) = opened {
                    tracing::warn!(%error, "the window closed before its space opened");
                }
            }
            None => super::open_main_window(Some(path.as_ref().into()), cx),
        });
    });
}

fn buy_license(window: &mut Window, cx: &mut App) {
    let core = core(cx).clone();
    let status = cx.background_spawn(async move { license_bootstrap_status(&core) });
    window
        .spawn(cx, async move |cx| {
            let status = status.await;
            let shown = cx.update(|window, cx| match status {
                Ok(status) => cx.open_url(&status.purchase_url),
                Err(error) => report_error("Could not open the license page", &error, window, cx),
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the window closed before the license page opened");
            }
        })
        .detach();
}

const ACTIVATE_TAB: [Command; 9] = [
    Command::ActivateTab1,
    Command::ActivateTab2,
    Command::ActivateTab3,
    Command::ActivateTab4,
    Command::ActivateTab5,
    Command::ActivateTab6,
    Command::ActivateTab7,
    Command::ActivateTab8,
    Command::ActivateTab9,
];

const SPLITS: [(Command, SplitEdge); 4] = [
    (Command::SplitEditorLeft, SplitEdge::Left),
    (Command::SplitEditorRight, SplitEdge::Right),
    (Command::SplitEditorAbove, SplitEdge::Top),
    (Command::SplitEditorBelow, SplitEdge::Bottom),
];

fn has_several_tabs(tabs: &WorkspaceTabs) -> bool {
    tabs.tabs().len() > 1
}

fn tabs(cx: &mut App) {
    navigation(
        Command::NewTab,
        cx,
        |_| true,
        |navigation, cx| {
            navigation.change(cx, WorkspaceTabs::open_blank);
        },
    );
    navigation(Command::NextTab, cx, has_several_tabs, |navigation, cx| {
        navigation.change(cx, WorkspaceTabs::activate_next);
    });
    navigation(
        Command::PreviousTab,
        cx,
        has_several_tabs,
        |navigation, cx| navigation.change(cx, WorkspaceTabs::activate_previous),
    );
    for (index, command) in ACTIVATE_TAB.into_iter().enumerate() {
        navigation(
            command,
            cx,
            |_| true,
            move |navigation, cx| {
                navigation.change(cx, |tabs| tabs.activate_index(index));
            },
        );
    }
    for (command, edge) in SPLITS {
        navigation(
            command,
            cx,
            |_| true,
            move |navigation, cx| {
                navigation.change(cx, |tabs| tabs.split_with_blank(edge));
            },
        );
    }
    navigation(
        Command::TogglePinActiveTab,
        cx,
        |tabs| tabs.active_target().is_some(),
        |navigation, cx| {
            navigation.change(cx, |tabs| {
                if let Some(id) = tabs.active_tab_id() {
                    tabs.toggle_pinned(id);
                }
            });
        },
    );
    let active_tab = |context: &ShellContext, cx: &App| {
        let navigation = context.navigation.read(cx);
        navigation.tabs().active_tab().cloned()
    };
    register_for_space_when(
        Command::CloseActiveTab,
        cx,
        move |context, cx| active_tab(context, cx).is_none_or(|tab| !tab.is_pinned),
        move |context, window, cx| match active_tab(context, cx) {
            Some(tab) => context.close_tab(tab.id, window, cx),
            None => close_window(window, cx),
        },
    );
    register_for_space_when(
        Command::CloseAllTabs,
        cx,
        |context, cx| {
            let mut tabs = context.navigation.read(cx).tabs().tabs().iter();
            tabs.any(|tab| !tab.is_pinned)
        },
        |context, window, cx| {
            let saved = context.saves.flush(cx);
            context.finish(
                saved,
                window,
                cx,
                |context, saved, window, cx| match saved {
                    Ok(()) => context.navigation.update(cx, |navigation, cx| {
                        navigation.change(cx, WorkspaceTabs::close_all)
                    }),
                    Err(error) => show_space_error(error, window, cx),
                },
            );
        },
    );
}

fn context_in(window: &Window, cx: &App) -> Option<ShellContext> {
    shell_in(window, cx)?.read(cx).context().cloned()
}

pub fn register_for_space(
    command: Command,
    cx: &mut App,
    act: impl Fn(&ShellContext, &mut Window, &mut App) + 'static,
) {
    register_for_space_when(command, cx, |_, _| true, act);
}

pub fn register_for_space_when(
    command: Command,
    cx: &mut App,
    enabled: impl Fn(&ShellContext, &App) -> bool + 'static,
    act: impl Fn(&ShellContext, &mut Window, &mut App) + 'static,
) {
    let is_enabled = move |window: &Window, cx: &App| {
        context_in(window, cx).is_some_and(|context| enabled(&context, cx))
    };
    register_when(command, cx, is_enabled, move |window, cx| {
        if let Some(context) = context_in(window, cx) {
            act(&context, window, cx);
        }
    });
}

fn navigation(
    command: Command,
    cx: &mut App,
    enabled: impl Fn(&WorkspaceTabs) -> bool + 'static,
    act: impl Fn(&mut super::Navigation, &mut gpui::Context<super::Navigation>) + 'static,
) {
    register_for_space_when(
        command,
        cx,
        move |context, cx| enabled(context.navigation.read(cx).tabs()),
        move |context, _, cx| {
            context
                .navigation
                .update(cx, |navigation, cx| act(navigation, cx));
        },
    );
}

use std::path::Path;

use glyph_core::api::SpaceEntry;
use gpui::{App, Entity, Window};

use super::{Location, Section, Shell, choose_space, open_space, shell_in};
use crate::commands::{Command, OpenSpaceAt, register, register_when};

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
    in_space(Command::CloseSpace, cx, |shell, window, cx| {
        shell.update(cx, |shell, cx| shell.leave_space(window, cx));
    });
    in_space(Command::RevealSpace, cx, |shell, _, cx| {
        if let Some(context) = shell.read(cx).context() {
            cx.reveal_path(Path::new(context.space.as_ref()));
        }
    });
    let in_shell = |window: &Window, cx: &App| shell_in(window, cx).is_some();
    register_when(Command::ToggleSidebar, cx, in_shell, |window, cx| {
        if let Some(shell) = shell_in(window, cx) {
            let layout = shell.read(cx).layout().clone();
            layout.update(cx, |layout, cx| layout.toggle_sidebar(window, cx));
        }
    });
    navigation(Command::GoBackNote, cx, |navigation, cx| {
        navigation.go_back(cx)
    });
    navigation(Command::GoForwardNote, cx, |navigation, cx| {
        navigation.go_forward(cx)
    });
    for (command, section) in SECTIONS {
        navigation(command, cx, move |navigation, cx| {
            navigation.open(Location::Section(section), cx);
        });
    }
    for (command, url) in LINKS {
        register(command, cx, move |_, cx| cx.open_url(url));
    }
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

fn space_is_open(window: &Window, cx: &App) -> bool {
    shell_in(window, cx).is_some_and(|shell| shell.read(cx).context().is_some())
}

fn in_space(
    command: Command,
    cx: &mut App,
    act: impl Fn(Entity<Shell>, &mut Window, &mut App) + 'static,
) {
    register_when(command, cx, space_is_open, move |window, cx| {
        if let Some(shell) = shell_in(window, cx) {
            act(shell, window, cx);
        }
    });
}

fn navigation(
    command: Command,
    cx: &mut App,
    act: impl Fn(&mut super::Navigation, &mut gpui::Context<super::Navigation>) + 'static,
) {
    in_space(command, cx, move |shell, _, cx| {
        let context = shell.read(cx).context().cloned();
        if let Some(context) = context {
            context
                .navigation
                .update(cx, |navigation, cx| act(navigation, cx));
        }
    });
}

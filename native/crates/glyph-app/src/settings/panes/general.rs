use gpui::{AnyElement, App, IntoElement, Window, div, prelude::*};

use crate::{
    commands::{Command, RunCommand},
    settings::{pane::Pane, parts::Section},
    t,
    theme::ActiveTheme as _,
};

const LINK: &str = "discord";

fn language_notice(cx: &App) -> impl IntoElement + use<> {
    let notice = t!("settings.general:language.communityNotice");
    let (before, rest) = notice
        .split_once(&format!("<{LINK}>"))
        .unwrap_or((&notice, ""));
    let (link, after) = rest.split_once(&format!("</{LINK}>")).unwrap_or(("", rest));
    let colors = cx.theme().colors;
    let words = |text: &str| -> Vec<_> {
        text.split_inclusive(' ')
            .map(|word| div().child(word.to_owned()))
            .collect()
    };
    div()
        .flex()
        .flex_wrap()
        .children(words(before))
        .child(
            div()
                .id("language-discord")
                .text_color(colors.interactive_accent)
                .hover(|style| style.underline())
                .tab_index(0)
                .child(link.to_owned())
                .on_click(|_, window, cx| {
                    cx.stop_propagation();
                    let discord = RunCommand(Command::OpenGlyphDiscord);
                    window.dispatch_action(Box::new(discord), cx);
                }),
        )
        .children(words(after))
}

pub(super) fn content(pane: &Pane, _: &mut Window, cx: &mut App) -> Vec<AnyElement> {
    let startup = Section::new(t!("settings.general:startup.sectionTitle")).row(
        pane.toggle(
            "general-resume-last-session",
            t!("settings.general:startup.openPreviousTabs.label"),
            cx,
        )
        .help(t!("settings.general:startup.openPreviousTabs.description")),
    );
    let tree = Section::new(t!("settings.general:fileTree.sectionTitle"))
        .row(
            pane.toggle(
                "general-file-tree-folder-counts",
                t!("settings.general:fileTree.folderCounts.label"),
                cx,
            )
            .help(t!("settings.general:fileTree.folderCounts.description")),
        )
        .row(
            pane.choice(
                "general-file-tree-sort",
                t!("settings.general:fileTree.sort.label"),
                cx,
            )
            .help(t!("settings.general:fileTree.sort.description")),
        );
    let region = Section::new(t!("settings.general:region.sectionTitle"))
        .row(
            pane.choice(
                "general-language",
                t!("settings.general:language.label"),
                cx,
            )
            .help(language_notice(cx)),
        )
        .row(
            pane.choice(
                "general-date-format",
                t!("settings.general:dateTime.dateFormat.label"),
                cx,
            )
            .help(t!("settings.general:dateTime.dateFormat.description")),
        );
    vec![
        startup.into_any_element(),
        tree.into_any_element(),
        region.into_any_element(),
    ]
}

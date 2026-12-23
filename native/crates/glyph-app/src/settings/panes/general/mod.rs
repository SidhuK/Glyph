mod license;

use gpui::{
    App, AppContext as _, Context, Entity, IntoElement, Render, Subscription, Window, div,
    prelude::*,
};

use crate::{
    commands::{Command, RunCommand},
    licensing::Activation,
    settings::{pane::Pane, parts::Section},
    t,
    theme::ActiveTheme as _,
    ui::{FocusRing as _, Named as _},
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
                .named_link(link.to_owned())
                .text_color(colors.text_primary)
                .border_b_1()
                .border_color(colors.text_primary)
                .cursor_pointer()
                .tab_index(0)
                .inner_focus_ring(cx)
                .child(link.to_owned())
                .on_click(|_, window, cx| {
                    cx.stop_propagation();
                    let discord = RunCommand(Command::OpenGlyphDiscord);
                    window.dispatch_action(Box::new(discord), cx);
                }),
        )
        .children(words(after))
}

pub(super) struct GeneralPane {
    pane: Pane,
    activation: Entity<Activation>,
    _changes: Subscription,
}

impl GeneralPane {
    pub fn new(pane: Pane, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let activation = cx.new(|cx| Activation::new(window, cx));
        Self {
            pane,
            _changes: cx.observe(&activation, |_, _, cx| cx.notify()),
            activation,
        }
    }
}

impl Render for GeneralPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let license = license::section(&self.activation, &self.pane, window, cx);
        let [startup, tree, region] = sections(&self.pane, cx);
        let content = [startup, tree, license, region];
        let content = content.map(IntoElement::into_any_element);
        super::frame(&self.pane, content.into(), cx)
    }
}

fn sections(pane: &Pane, cx: &App) -> [Section; 3] {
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
    [startup, tree, region]
}

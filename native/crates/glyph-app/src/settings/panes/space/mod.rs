mod attachments;
mod folder_field;
mod folders;
mod search_index;
mod templates;

use gpui::{AppContext as _, Context, Entity, IntoElement, Render, Window, prelude::*};

use self::{
    attachments::AttachmentLocation,
    folder_field::{FolderField, FolderSetting},
    folders::{DAILY_NOTES, INBOX, QUICK_NOTES},
    search_index::SearchIndex,
    templates::Templates,
};
use crate::{
    settings::{pane::Pane, parts::Section},
    t,
};

pub(super) struct SpacePane {
    pane: Pane,
    inbox: Entity<FolderField>,
    daily_notes: Entity<FolderField>,
    quick_notes: Entity<FolderField>,
    templates: Entity<Templates>,
    attachments: Entity<AttachmentLocation>,
    index: Entity<SearchIndex>,
}

const PERIODS: [(&str, &str); 3] = [
    ("space-weekly-notes", "week"),
    ("space-monthly-notes", "month"),
    ("space-quarterly-notes", "quarter"),
];

impl SpacePane {
    pub fn new(pane: Pane, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let folder = |setting: FolderSetting, cx: &mut Context<Self>| {
            let pane = pane.clone();
            cx.new(|_| FolderField::new(pane, setting))
        };
        let shared = pane.clone();
        Self {
            inbox: folder(INBOX, cx),
            daily_notes: folder(DAILY_NOTES, cx),
            quick_notes: folder(QUICK_NOTES, cx),
            templates: cx.new(|cx| Templates::new(shared.clone(), cx)),
            attachments: cx.new(|cx| AttachmentLocation::new(shared.clone(), window, cx)),
            index: cx.new(|_| SearchIndex::new(shared)),
            pane,
        }
    }

    fn daily_section(&self, cx: &Context<Self>) -> Section {
        let folder = self
            .pane
            .row(
                "space-daily-notes-folder",
                t!("settings.general:space.dailyNotes.folder"),
                cx,
            )
            .help(t!("settings.general:space.dailyNotes.description"))
            .control(self.daily_notes.clone());
        let periods = PERIODS.map(|(id, name)| {
            let text = |part: &str| t!(&format!("settings.general:periodNotes.{name}.{part}"));
            self.pane
                .toggle(id, text("label"), cx)
                .help(text("description"))
                .period()
        });
        Section::new(t!("settings.general:space.dailyNotes.sectionTitle"))
            .row(folder)
            .rows(periods)
    }
}

impl Render for SpacePane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let inbox = Section::new(t!("settings.general:newNotes.sectionTitle")).row(
            self.pane
                .row(
                    "space-default-new-note-folder",
                    t!("settings.general:newNotes.defaultFolder.label"),
                    cx,
                )
                .help(t!("settings.general:newNotes.defaultFolder.description"))
                .control(self.inbox.clone()),
        );
        let archive =
            Section::new(t!("settings.general:archive.sectionTitle")).row(self.pane.toggle(
                "space-archive-enabled",
                t!("settings.general:archive.enable"),
                cx,
            ));
        let tree = Section::new(t!("settings.general:fileTree.sectionTitle")).row(
            self.pane
                .toggle(
                    "space-show-non-markdown-files",
                    t!("settings.general:fileTree.nonMarkdownFiles.label"),
                    cx,
                )
                .help(t!("settings.general:fileTree.nonMarkdownFiles.description")),
        );
        let quick = Section::new(t!("settings.general:space.quickNotes.sectionTitle")).row(
            self.pane
                .row(
                    "space-quick-notes-folder",
                    t!("settings.general:space.quickNotes.folder"),
                    cx,
                )
                .help(t!("settings.general:space.quickNotes.description"))
                .control(self.quick_notes.clone()),
        );
        let content = vec![
            inbox.into_any_element(),
            self.daily_section(cx).into_any_element(),
            archive.into_any_element(),
            tree.into_any_element(),
            self.templates.clone().into_any_element(),
            self.attachments.clone().into_any_element(),
            quick.into_any_element(),
            self.index.clone().into_any_element(),
        ];
        super::frame(&self.pane, content, cx)
    }
}

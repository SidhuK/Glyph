use glyph_core::{
    folio::{FolioCollection, FolioQuery, FolioScope, folio_list_scope},
    rel_path::parent_dir,
};
use gpui::{App, SharedString};

use crate::{
    notes::{ListedFiles, NoteQuery},
    shell::{Section, ShellContext},
    t,
};

pub(super) struct Source {
    pub scope: FolioScope,
    pub inbox: Option<String>,
}

impl Source {
    pub fn of(context: &ShellContext, cx: &App) -> Self {
        let settings = context.settings(cx);
        let sidebar = context.sidebar.read(cx);
        let collection = sidebar.browsed().and_then(|section| match section {
            Section::Inbox => Some(FolioCollection::Inbox),
            Section::Archive => Some(FolioCollection::Archive),
            _ => None,
        });
        let inbox = settings.note_creation.default_folder.clone();
        let inbox = inbox.filter(|folder| !folder.is_empty());
        Self {
            scope: folio_list_scope(
                sidebar.scope(),
                collection,
                inbox.as_deref(),
                settings.archive.enabled,
            ),
            inbox,
        }
    }

    pub fn title(&self) -> SharedString {
        match &self.scope {
            FolioScope::Archive => t!("sidebar.archive"),
            FolioScope::Folder(folder) if self.inbox.as_ref() == Some(folder) => {
                t!("sidebar.inbox")
            }
            scope => scope
                .name()
                .map_or_else(|| t!("sidebar.allNotes"), Into::into),
        }
    }

    pub fn new_note_folder(&self) -> String {
        match &self.scope {
            FolioScope::Folder(folder) => folder.clone(),
            _ => self.inbox.clone().unwrap_or_default(),
        }
    }

    pub fn names_new_notes(&self) -> bool {
        matches!(self.scope, FolioScope::All | FolioScope::Folder(_))
    }

    pub fn shows_folder_of(&self, path: &str) -> bool {
        let parent = parent_dir(path);
        !parent.is_empty() && self.scope.folder().as_deref() != Some(parent)
    }

    pub fn query(&self, text: &str, context: &ShellContext, cx: &App) -> NoteQuery {
        let settings = context.settings(cx);
        let files = match settings.ui.show_non_markdown_files {
            _ if !self.scope.lists_files() => ListedFiles::None,
            true => ListedFiles::All,
            false => ListedFiles::Canvases,
        };
        NoteQuery {
            notes: FolioQuery {
                scope: self.scope.clone(),
                sort: settings.ui.folio_sort_mode,
                text: text.trim().to_owned(),
                pinned_paths: context.files.read(cx).pinned().to_vec(),
                paths: None,
            },
            files,
            templates_folder: settings.templates.folder.clone(),
        }
    }
}

use glyph_core::{folio::FolioScope, workspace::is_notes_home};
use gpui::App;

use super::SidebarView;
use crate::shell::{Location, PanelId, Section, ShellContext};

impl ShellContext {
    pub fn open_path(&self, cx: &App) -> Option<String> {
        let navigation = self.navigation.read(cx);
        navigation
            .current()
            .and_then(|location| location.file().map(ToString::to_string))
    }

    pub fn is_notes_home(&self, cx: &App) -> bool {
        let navigation = self.navigation.read(cx);
        let target = match navigation.current() {
            Some(Location::File(path)) => Some(path.to_string()),
            Some(Location::Section(section)) => Some(section.tab_id().to_owned()),
            None => None,
        };
        is_notes_home(target.as_deref(), self.settings(cx).ui.folio_mode)
    }

    pub fn browses_notes(&self, cx: &App) -> bool {
        self.settings(cx).ui.folio_mode || self.navigation.read(cx).is_at(Section::AllNotes)
    }

    pub fn shown_scope<'a>(&self, cx: &'a App) -> Option<&'a FolioScope> {
        let navigation = self.navigation.read(cx);
        let in_collection = navigation.is_at(Section::Inbox) || navigation.is_at(Section::Archive);
        let sidebar = self.sidebar.read(cx);
        let shown = self.browses_notes(cx) && !in_collection && sidebar.browsed().is_none();
        shown.then(|| sidebar.scope())
    }

    pub(crate) fn home_folder(&self, cx: &App) -> Option<String> {
        if !self.is_notes_home(cx) {
            return None;
        }
        match self.sidebar.read(cx).scope() {
            FolioScope::Folder(folder) => Some(folder.clone()),
            _ => None,
        }
    }

    pub fn browse_folder(&self, dir: &str, cx: &mut App) {
        let scope = if dir.is_empty() {
            FolioScope::All
        } else {
            FolioScope::Folder(dir.to_owned())
        };
        self.files.update(cx, |files, cx| {
            files.select_dir(Some(dir.to_owned().into()), cx);
        });
        self.browse(scope, cx);
    }

    pub fn open_section(&self, section: Section, cx: &mut App) {
        if section == Section::AllNotes {
            self.browse(FolioScope::All, cx);
        }
        if section == Section::Agent {
            self.layout
                .update(cx, |layout, cx| layout.close_panel(PanelId::Assistant, cx));
        }
        self.open(Location::Section(section), cx);
    }

    pub fn browse(&self, scope: FolioScope, cx: &mut App) {
        self.sidebar
            .update(cx, |sidebar, cx| sidebar.set_scope(scope, cx));
    }

    pub fn show_sidebar_view(&self, view: SidebarView, cx: &mut App) {
        let sidebar = self.sidebar.read(cx);
        let leaves_folder = sidebar.folder_tab().is_some();
        let changes = leaves_folder || sidebar.view() != view;
        if !changes {
            return;
        }
        if self.browses_notes(cx) {
            if leaves_folder || view != SidebarView::Tags {
                self.browse_folder("", cx);
            }
        } else if leaves_folder {
            self.files
                .update(cx, |files, cx| files.select_dir(Some("".into()), cx));
        }
        self.sidebar
            .update(cx, |sidebar, cx| sidebar.show(view, cx));
        if view == SidebarView::Tags {
            self.tags.update(cx, |tags, cx| tags.load(cx));
        }
    }

    pub fn show_folder_tab(&self, folder: &str, cx: &mut App) {
        if self.browses_notes(cx) {
            self.browse_folder(folder, cx);
        } else {
            let dir = folder.to_owned().into();
            self.files
                .update(cx, |files, cx| files.select_dir(Some(dir), cx));
        }
        let folder = folder.to_owned().into();
        self.sidebar
            .update(cx, |sidebar, cx| sidebar.show_folder_tab(folder, cx));
    }

    pub(crate) fn follow_browsed(&self, cx: &mut App) {
        let navigation = self.navigation.read(cx);
        let browsed = match navigation.current() {
            Some(Location::Section(section @ (Section::Inbox | Section::Archive))) => Some(section),
            _ if self.is_notes_home(cx) => None,
            _ => return,
        };
        self.sidebar
            .update(cx, |sidebar, cx| sidebar.set_browsed(browsed, cx));
    }
}

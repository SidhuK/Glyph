use gpui::{Context, EventEmitter, SharedString};

use crate::{assets::IconName, shell::Section, t};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SidebarView {
    #[default]
    Files,
    Pinned,
    Tags,
    Recents,
}

impl SidebarView {
    pub const ALL: [Self; 4] = [Self::Files, Self::Pinned, Self::Tags, Self::Recents];

    pub fn label(self) -> SharedString {
        match self {
            Self::Files => t!("sidebar.files"),
            Self::Pinned => t!("sidebar.pinned"),
            Self::Tags => t!("tags.header"),
            Self::Recents => t!("sidebar.recents"),
        }
    }

    pub fn icon(self) -> IconName {
        match self {
            Self::Files => IconName::Folder01Icon,
            Self::Pinned => IconName::PinIcon,
            Self::Tags => IconName::Tag01Icon,
            Self::Recents => IconName::HistoryIcon,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SidebarEvent {
    Shown(SidebarView),
    Reveal(SharedString),
}

#[derive(Default)]
pub struct SidebarState {
    view: SidebarView,
    browsed: Option<Section>,
}

impl EventEmitter<SidebarEvent> for SidebarState {}

impl SidebarState {
    pub fn view(&self) -> SidebarView {
        self.view
    }

    pub fn show(&mut self, view: SidebarView, cx: &mut Context<Self>) {
        if self.view != view {
            self.view = view;
            cx.emit(SidebarEvent::Shown(view));
            cx.notify();
        }
    }

    pub fn browsed(&self) -> Option<Section> {
        self.browsed
    }

    pub fn set_browsed(&mut self, section: Option<Section>, cx: &mut Context<Self>) {
        if self.browsed != section {
            self.browsed = section;
            cx.notify();
        }
    }

    pub fn reveal(&mut self, folder: SharedString, cx: &mut Context<Self>) {
        self.show(SidebarView::Files, cx);
        cx.emit(SidebarEvent::Reveal(folder));
    }
}

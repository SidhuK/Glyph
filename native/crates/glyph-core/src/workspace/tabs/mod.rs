mod close;
mod history;
mod open;
mod paths;
mod restore;
mod split;
#[cfg(test)]
mod tests;

pub use split::{TabDrop, WorkspacePane};

use indexmap::IndexMap;
use std::collections::{HashMap, HashSet};

use super::split_layout::{SplitNode, PRIMARY_EDITOR_PANE_ID};
use crate::rel_path::is_markdown_path;
use history::NoteHistory;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TabId(u64);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum TabContent {
    #[default]
    Blank,
    File(String),
    Special(String),
}

impl TabContent {
    pub fn target(&self) -> Option<&str> {
        match self {
            Self::Blank => None,
            Self::File(target) | Self::Special(target) => Some(target),
        }
    }

    pub fn file_path(&self) -> Option<&str> {
        match self {
            Self::File(path) => Some(path),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceTab {
    pub id: TabId,
    pub pane_id: String,
    pub content: TabContent,
    pub is_pinned: bool,
    pub renamed_from: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct WorkspaceTabs {
    tabs: Vec<WorkspaceTab>,
    active: Option<TabId>,
    active_by_pane: IndexMap<String, Option<TabId>>,
    layout: SplitNode,
    dirty: HashSet<String>,
    history: HashMap<TabId, NoteHistory>,
    last_id: u64,
    revision: u64,
    committed_target: Option<String>,
    opened_file: Option<String>,
}

impl WorkspaceTabs {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn tabs(&self) -> &[WorkspaceTab] {
        &self.tabs
    }

    pub fn tab(&self, id: TabId) -> Option<&WorkspaceTab> {
        self.tabs.iter().find(|tab| tab.id == id)
    }

    pub fn layout(&self) -> &SplitNode {
        &self.layout
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn active_tab_id(&self) -> Option<TabId> {
        self.active
    }

    pub fn active_tab(&self) -> Option<&WorkspaceTab> {
        self.tab(self.active?)
    }

    pub fn active_target(&self) -> Option<&str> {
        self.active_tab()?.content.target()
    }

    pub fn active_file_path(&self) -> Option<&str> {
        self.active_tab()?.content.file_path()
    }

    pub fn active_note_path(&self) -> Option<&str> {
        self.active_file_path()
            .filter(|path| is_markdown_path(path))
    }

    pub fn open_note_paths(&self) -> Vec<&str> {
        let mut paths = Vec::new();
        for path in self.tabs.iter().filter_map(|tab| tab.content.file_path()) {
            if is_markdown_path(path) && !paths.contains(&path) {
                paths.push(path);
            }
        }
        paths
    }

    pub fn focused_pane_id(&self) -> &str {
        self.active_tab()
            .map_or(PRIMARY_EDITOR_PANE_ID, |tab| &tab.pane_id)
    }

    pub fn is_dirty(&self, path: &str) -> bool {
        self.dirty.contains(path)
    }

    pub fn dirty_paths(&self) -> impl Iterator<Item = &str> {
        self.dirty.iter().map(String::as_str)
    }

    pub fn set_dirty(&mut self, path: &str, is_dirty: bool) {
        if is_dirty {
            self.dirty.insert(path.to_string());
        } else {
            self.dirty.remove(path);
        }
    }

    pub fn take_opened_file(&mut self) -> Option<String> {
        self.opened_file.take()
    }

    fn create_tab(&mut self, content: TabContent, pane_id: &str) -> WorkspaceTab {
        self.last_id += 1;
        WorkspaceTab {
            id: TabId(self.last_id),
            pane_id: pane_id.to_string(),
            content,
            is_pinned: false,
            renamed_from: None,
        }
    }

    fn index_of(&self, id: TabId) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id == id)
    }

    fn first_tab_in_pane(&self, pane_id: &str) -> Option<TabId> {
        self.tabs
            .iter()
            .find(|tab| tab.pane_id == pane_id)
            .map(|tab| tab.id)
    }

    fn active_tab_in_pane(&self, pane_id: &str) -> Option<TabId> {
        self.active_by_pane
            .get(pane_id)
            .copied()
            .flatten()
            .filter(|id| self.tab(*id).is_some_and(|tab| tab.pane_id == pane_id))
            .or_else(|| self.first_tab_in_pane(pane_id))
    }

    fn has_target(&self, target: &str) -> bool {
        self.tabs
            .iter()
            .any(|tab| tab.content.target() == Some(target))
    }

    fn commit(&mut self, active: Option<TabId>) {
        self.active = active;
        let mut active_by_pane: IndexMap<String, Option<TabId>> = IndexMap::new();
        for tab in &self.tabs {
            if !active_by_pane.contains_key(&tab.pane_id) {
                let pane_active = self.active_tab_in_pane(&tab.pane_id);
                active_by_pane.insert(tab.pane_id.clone(), pane_active);
            }
        }
        active_by_pane.insert(self.focused_pane_id().to_string(), active);
        self.active_by_pane = active_by_pane;
        self.revision += 1;
        let target = self.active_target().map(str::to_string);
        if target != self.committed_target {
            if let Some(path) = self.active_file_path() {
                self.opened_file = Some(path.to_string());
            }
        }
        self.committed_target = target;
    }
}

use super::super::split_layout::SplitEdge;
use super::history::NoteHistory;
use super::{TabContent, TabId, WorkspaceTab, WorkspaceTabs};
use crate::rel_path::is_workspace_document_path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabDrop {
    Center,
    Edge(SplitEdge),
}

#[derive(Clone, Debug)]
pub struct WorkspacePane<'a> {
    pub id: &'a str,
    pub tabs: Vec<&'a WorkspaceTab>,
    pub active_tab: Option<&'a WorkspaceTab>,
    pub can_go_back: bool,
    pub can_go_forward: bool,
}

impl WorkspaceTabs {
    pub fn pane<'a>(&'a self, pane_id: &'a str) -> WorkspacePane<'a> {
        let active = self.active_tab_in_pane(pane_id);
        let history = active.and_then(|id| self.history.get(&id));
        WorkspacePane {
            id: pane_id,
            tabs: self
                .tabs
                .iter()
                .filter(|tab| tab.pane_id == pane_id)
                .collect(),
            active_tab: active.and_then(|id| self.tab(id)),
            can_go_back: history.is_some_and(NoteHistory::can_go_back),
            can_go_forward: history.is_some_and(NoteHistory::can_go_forward),
        }
    }

    pub fn panes(&self) -> Vec<WorkspacePane<'_>> {
        self.layout
            .pane_ids()
            .into_iter()
            .map(|pane_id| self.pane(pane_id))
            .collect()
    }

    pub fn open_file_in_pane(&mut self, path: &str, pane_id: &str) -> bool {
        if !is_workspace_document_path(path) {
            return false;
        }
        if let Some(existing) = self.file_tab(path) {
            self.commit(Some(existing));
            return true;
        }
        let blank = self.active_tab_in_pane(pane_id).filter(|id| {
            self.tab(*id)
                .is_some_and(|tab| tab.content == TabContent::Blank)
        });
        let content = TabContent::File(path.to_string());
        let id = match blank.and_then(|id| self.index_of(id)) {
            Some(index) => {
                self.tabs[index].content = content;
                self.tabs[index].id
            }
            None => {
                let tab = self.create_tab(content, pane_id);
                let id = tab.id;
                self.tabs.push(tab);
                id
            }
        };
        self.history.remove(&id);
        self.push_history(id, path);
        self.commit(Some(id));
        true
    }

    fn split_layout_at(&mut self, pane_id: &str, edge: SplitEdge) -> Option<String> {
        let new_pane_id = format!("editor-pane-{}", uuid::Uuid::new_v4());
        let split_id = format!("editor-split-{}", uuid::Uuid::new_v4());
        self.layout
            .split_pane(pane_id, &new_pane_id, &split_id, edge)
            .then_some(new_pane_id)
    }

    fn split_with(&mut self, pane_id: &str, edge: SplitEdge, content: TabContent) {
        let Some(new_pane_id) = self.split_layout_at(pane_id, edge) else {
            return;
        };
        let tab = self.create_tab(content, &new_pane_id);
        let id = tab.id;
        if let Some(path) = tab.content.file_path().map(str::to_string) {
            self.push_history(id, &path);
        }
        self.tabs.push(tab);
        self.commit(Some(id));
    }

    pub fn split_with_file(&mut self, pane_id: &str, edge: SplitEdge, path: &str) {
        if !is_workspace_document_path(path) {
            return;
        }
        match self.file_tab(path) {
            Some(existing) => self.commit(Some(existing)),
            None => self.split_with(pane_id, edge, TabContent::File(path.to_string())),
        }
    }

    pub fn split_with_blank(&mut self, edge: SplitEdge) {
        let pane_id = self.focused_pane_id().to_string();
        self.split_with(&pane_id, edge, TabContent::Blank);
    }

    pub fn move_tab(&mut self, id: TabId, target_pane_id: &str, drop: TabDrop) {
        let Some(index) = self.index_of(id) else {
            return;
        };
        match drop {
            TabDrop::Center => self.move_into_pane(index, target_pane_id),
            TabDrop::Edge(edge) => self.move_into_new_pane(index, target_pane_id, edge),
        }
    }

    fn move_into_pane(&mut self, index: usize, target_pane_id: &str) {
        let source = self.tabs[index].clone();
        let existing = self.tabs.iter().find(|tab| {
            tab.pane_id == target_pane_id
                && tab.content != TabContent::Blank
                && tab.content == source.content
        });
        if let Some(existing) = existing.map(|tab| tab.id) {
            self.commit(Some(existing));
            return;
        }
        if source.pane_id != target_pane_id {
            self.tabs[index].pane_id = target_pane_id.to_string();
            if !self.pane_has_tabs(&source.pane_id) && self.layout.pane_ids().len() > 1 {
                self.remove_pane_from_layout(&source.pane_id);
            }
        }
        self.commit(Some(source.id));
    }

    fn move_into_new_pane(&mut self, index: usize, target_pane_id: &str, edge: SplitEdge) {
        let Some(new_pane_id) = self.split_layout_at(target_pane_id, edge) else {
            return;
        };
        let source_pane_id = std::mem::replace(&mut self.tabs[index].pane_id, new_pane_id);
        let id = self.tabs[index].id;
        if !self.pane_has_tabs(&source_pane_id) {
            let blank = self.create_tab(TabContent::Blank, &source_pane_id);
            self.tabs.push(blank);
        }
        self.commit(Some(id));
    }

    pub fn resize_split(&mut self, split_id: &str, ratio: f64) {
        if self.layout.set_split_ratio(split_id, ratio) {
            self.revision += 1;
        }
    }
}

use super::{TabContent, TabId, WorkspaceTabs};
use crate::rel_path::is_workspace_document_path;

impl WorkspaceTabs {
    pub fn activate(&mut self, id: TabId) {
        if self.tab(id).is_some() {
            self.commit(Some(id));
        }
    }

    pub fn focus_pane(&mut self, pane_id: &str) {
        if self.focused_pane_id() != pane_id {
            self.commit(self.active_tab_in_pane(pane_id));
        }
    }

    pub(super) fn file_tab(&self, path: &str) -> Option<TabId> {
        self.tabs
            .iter()
            .find(|tab| tab.content.file_path() == Some(path))
            .map(|tab| tab.id)
    }

    pub(super) fn show_in_tab(&mut self, id: TabId, content: TabContent) {
        let Some(index) = self.index_of(id) else {
            return;
        };
        let tab = &mut self.tabs[index];
        let previous = std::mem::replace(&mut tab.content, content);
        tab.renamed_from = None;
        if let Some(path) = previous.file_path() {
            self.dirty.remove(path);
        }
        self.commit(Some(id));
    }

    fn show(&mut self, content: TabContent) -> TabId {
        let active = self.active_tab().cloned();
        match active {
            Some(tab) if !tab.is_pinned => {
                self.show_in_tab(tab.id, content);
                tab.id
            }
            active => {
                let index = active
                    .and_then(|tab| self.index_of(tab.id))
                    .map_or(self.tabs.len(), |index| index + 1);
                let pane_id = self.focused_pane_id().to_string();
                let tab = self.create_tab(content, &pane_id);
                let id = tab.id;
                self.tabs.insert(index, tab);
                self.commit(Some(id));
                id
            }
        }
    }

    fn forget_blank_history(&mut self) {
        if let Some(tab) = self.active_tab() {
            if tab.content == TabContent::Blank {
                let id = tab.id;
                self.history.remove(&id);
            }
        }
    }

    pub fn open_file(&mut self, path: &str) -> bool {
        if !is_workspace_document_path(path) {
            return false;
        }
        if let Some(existing) = self.file_tab(path) {
            self.commit(Some(existing));
            return true;
        }
        self.forget_blank_history();
        let tab = self.show(TabContent::File(path.to_string()));
        self.push_history(tab, path);
        true
    }

    pub fn open_special(&mut self, target: &str) {
        let pane_id = self.focused_pane_id();
        let existing = self
            .tabs
            .iter()
            .find(|tab| tab.pane_id == pane_id && tab.content.target() == Some(target))
            .map(|tab| tab.id);
        if existing.is_some() {
            self.commit(existing);
            return;
        }
        self.forget_blank_history();
        self.show(TabContent::Special(target.to_string()));
    }

    pub fn open_blank(&mut self) {
        let pane_id = self.focused_pane_id().to_string();
        self.open_blank_in_pane(&pane_id);
    }

    pub fn open_blank_in_pane(&mut self, pane_id: &str) {
        let tab = self.create_tab(TabContent::Blank, pane_id);
        let id = tab.id;
        self.tabs.push(tab);
        self.commit(Some(id));
    }

    pub fn replace_active_with_blank(&mut self) {
        let active = self.active_tab().cloned();
        if let Some(tab) = &active {
            if tab.content == TabContent::Blank {
                return;
            }
            if !tab.is_pinned {
                self.history.remove(&tab.id);
            }
        }
        self.show(TabContent::Blank);
    }

    pub fn toggle_pinned(&mut self, id: TabId) {
        let Some(index) = self.index_of(id) else {
            return;
        };
        let tab = &mut self.tabs[index];
        if tab.content != TabContent::Blank {
            tab.is_pinned = !tab.is_pinned;
            self.commit(self.active);
        }
    }

    pub fn reorder(&mut self, moved: TabId, target: TabId) {
        let (Some(from), Some(to)) = (self.index_of(moved), self.index_of(target)) else {
            return;
        };
        if from != to && self.tabs[from].pane_id == self.tabs[to].pane_id {
            let tab = self.tabs.remove(from);
            self.tabs.insert(to, tab);
            self.commit(self.active);
        }
    }

    fn focused_pane_tabs(&self) -> Vec<TabId> {
        let pane_id = self.focused_pane_id();
        self.tabs
            .iter()
            .filter(|tab| tab.pane_id == pane_id)
            .map(|tab| tab.id)
            .collect()
    }

    pub fn activate_next(&mut self) {
        let tabs = self.focused_pane_tabs();
        let current = tabs.iter().position(|id| Some(*id) == self.active);
        let next = current.map_or(0, |index| index + 1);
        if !tabs.is_empty() {
            self.commit(Some(tabs[next % tabs.len()]));
        }
    }

    pub fn activate_previous(&mut self) {
        let tabs = self.focused_pane_tabs();
        let current = tabs.iter().position(|id| Some(*id) == self.active);
        if !tabs.is_empty() {
            let previous = current.unwrap_or(0) + tabs.len() - 1;
            self.commit(Some(tabs[previous % tabs.len()]));
        }
    }

    pub fn activate_index(&mut self, index: usize) -> bool {
        let tab = self.focused_pane_tabs().get(index).copied();
        if tab.is_some() {
            self.commit(tab);
        }
        tab.is_some()
    }
}

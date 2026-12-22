use super::super::split_layout::{SplitNode, PRIMARY_EDITOR_PANE_ID};
use super::{TabId, WorkspaceTabs};

impl WorkspaceTabs {
    pub(super) fn neighbour_in_pane(&self, index: usize, pane_id: &str) -> Option<TabId> {
        let in_pane = |tab: &&super::WorkspaceTab| tab.pane_id == pane_id;
        let (before, after) = self.tabs.split_at(index.min(self.tabs.len()));
        after
            .iter()
            .find(in_pane)
            .or_else(|| before.iter().rev().find(in_pane))
            .map(|tab| tab.id)
    }

    pub(super) fn pane_has_tabs(&self, pane_id: &str) -> bool {
        self.first_tab_in_pane(pane_id).is_some()
    }

    pub(super) fn remove_pane_from_layout(&mut self, pane_id: &str) {
        if let Some(layout) = std::mem::take(&mut self.layout).without_pane(pane_id) {
            self.layout = layout;
        }
    }

    pub fn close(&mut self, id: TabId) {
        let Some(index) = self.index_of(id) else {
            return;
        };
        if self.tabs[index].is_pinned {
            return;
        }
        let was_focused = self.tabs[index].pane_id == self.focused_pane_id();
        let removed = self.tabs.remove(index);
        self.history.remove(&id);
        if let Some(path) = removed.content.file_path() {
            if !self.has_target(path) {
                self.dirty.remove(path);
            }
        }
        let mut active = match self.active {
            Some(active) if active != id => Some(active),
            _ => self.neighbour_in_pane(index, &removed.pane_id),
        };
        if self.tabs.is_empty() {
            self.layout = SplitNode::default();
        } else if !self.pane_has_tabs(&removed.pane_id) && self.layout.pane_ids().len() > 1 {
            self.remove_pane_from_layout(&removed.pane_id);
            if was_focused {
                active = self.active_tab_in_pane(self.layout.first_pane_id());
            }
        }
        self.commit(active);
    }

    pub fn close_active(&mut self) {
        if let Some(active) = self.active {
            self.close(active);
        }
    }

    pub fn close_all(&mut self) {
        self.layout = SplitNode::default();
        self.tabs.retain(|tab| tab.is_pinned);
        for tab in &mut self.tabs {
            tab.pane_id = PRIMARY_EDITOR_PANE_ID.to_string();
        }
        let active = self
            .active
            .filter(|id| self.tab(*id).is_some())
            .or_else(|| self.tabs.first().map(|tab| tab.id));
        let tabs = &self.tabs;
        self.history
            .retain(|id, _| tabs.iter().any(|tab| tab.id == *id));
        self.dirty.retain(|path| {
            tabs.iter()
                .any(|tab| tab.content.target() == Some(path.as_str()))
        });
        self.commit(active);
    }
}

use super::{TabId, WorkspaceTabs};
use crate::rel_path::is_markdown_path;

#[derive(Clone, Debug, Default)]
pub(super) struct NoteHistory {
    entries: Vec<String>,
    index: usize,
}

impl NoteHistory {
    pub(super) fn starting_at(path: &str) -> Self {
        Self {
            entries: vec![path.to_string()],
            index: 0,
        }
    }

    fn push(&mut self, path: &str) {
        if self
            .entries
            .get(self.index)
            .is_some_and(|entry| entry == path)
        {
            return;
        }
        self.entries.truncate(self.index + 1);
        self.entries.push(path.to_string());
        self.index = self.entries.len() - 1;
    }

    fn step(&mut self, step: HistoryStep) -> Option<String> {
        let index = match step {
            HistoryStep::Back => self.index.checked_sub(1)?,
            HistoryStep::Forward => self.index + 1,
        };
        let path = self.entries.get(index)?.clone();
        self.index = index;
        Some(path)
    }

    pub(super) fn rename(&mut self, rename: impl Fn(&str) -> Option<String>) {
        for entry in &mut self.entries {
            if let Some(renamed) = rename(entry) {
                *entry = renamed;
            }
        }
    }

    pub(super) fn remove(&mut self, is_removed: impl Fn(&str) -> bool) -> bool {
        let removed_before = self
            .entries
            .iter()
            .take(self.index + 1)
            .filter(|entry| is_removed(entry))
            .count();
        self.entries.retain(|entry| !is_removed(entry));
        self.index = self.index.saturating_sub(removed_before);
        !self.entries.is_empty()
    }

    pub(super) fn can_go_back(&self) -> bool {
        self.index > 0
    }

    pub(super) fn can_go_forward(&self) -> bool {
        self.index + 1 < self.entries.len()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HistoryStep {
    Back,
    Forward,
}

impl WorkspaceTabs {
    pub(super) fn push_history(&mut self, tab: TabId, path: &str) {
        if is_markdown_path(path) {
            self.history
                .entry(tab)
                .and_modify(|history| history.push(path))
                .or_insert_with(|| NoteHistory::starting_at(path));
        }
    }

    fn step_history(&mut self, tab: Option<TabId>, step: HistoryStep) {
        let Some(tab) = tab else { return };
        let Some(path) = self
            .history
            .get_mut(&tab)
            .and_then(|history| history.step(step))
        else {
            return;
        };
        self.active = Some(tab);
        self.show_in_tab(tab, super::TabContent::File(path));
    }

    pub fn go_back(&mut self) {
        self.step_history(self.active, HistoryStep::Back);
    }

    pub fn go_forward(&mut self) {
        self.step_history(self.active, HistoryStep::Forward);
    }

    pub fn go_back_in_pane(&mut self, pane_id: &str) {
        self.step_history(self.active_tab_in_pane(pane_id), HistoryStep::Back);
    }

    pub fn go_forward_in_pane(&mut self, pane_id: &str) {
        self.step_history(self.active_tab_in_pane(pane_id), HistoryStep::Forward);
    }

    pub fn can_go_back(&self) -> bool {
        self.active
            .and_then(|tab| self.history.get(&tab))
            .is_some_and(NoteHistory::can_go_back)
    }

    pub fn can_go_forward(&self) -> bool {
        self.active
            .and_then(|tab| self.history.get(&tab))
            .is_some_and(NoteHistory::can_go_forward)
    }
}

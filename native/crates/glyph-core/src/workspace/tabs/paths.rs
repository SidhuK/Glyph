use super::{TabContent, WorkspaceTabs};
use crate::rel_path::is_same_or_inside;

fn is_affected(path: &str, target: &str, recursive: bool) -> bool {
    path == target || (recursive && is_same_or_inside(path, target))
}

impl WorkspaceTabs {
    pub fn remove_path(&mut self, path: &str, recursive: bool) {
        let is_removed = |candidate: &str| is_affected(candidate, path, recursive);
        let count = self.tabs.len();
        let active_index = self.active.and_then(|id| self.index_of(id));
        let active_pane = self.focused_pane_id().to_string();
        let kept_before_active = self
            .tabs
            .iter()
            .take(active_index.unwrap_or(0))
            .filter(|tab| !tab.content.file_path().is_some_and(is_removed))
            .count();
        self.tabs
            .retain(|tab| !tab.content.file_path().is_some_and(is_removed));
        let tabs = &self.tabs;
        self.history.retain(|id, history| {
            tabs.iter().any(|tab| tab.id == *id) && history.remove(is_removed)
        });
        self.dirty.retain(|path| !is_removed(path));
        if self.tabs.len() == count {
            return;
        }
        let active = self
            .active
            .filter(|id| self.tab(*id).is_some())
            .or_else(|| self.neighbour_in_pane(kept_before_active, &active_pane));
        let pane_ids: Vec<String> = self
            .layout
            .pane_ids()
            .into_iter()
            .map(str::to_string)
            .collect();
        for pane_id in pane_ids {
            if !self.pane_has_tabs(&pane_id) {
                let blank = self.create_tab(TabContent::Blank, &pane_id);
                self.tabs.push(blank);
            }
        }
        self.commit(active.or_else(|| self.first_tab_in_pane(&active_pane)));
    }

    pub fn rename_path(&mut self, from: &str, to: &str, recursive: bool) {
        let renamed = |path: &str| {
            is_affected(path, from, recursive).then(|| format!("{to}{}", &path[from.len()..]))
        };
        let mut has_changed = false;
        for tab in &mut self.tabs {
            if let TabContent::File(path) = &mut tab.content {
                if let Some(new_path) = renamed(path) {
                    tab.renamed_from = Some(std::mem::replace(path, new_path));
                    has_changed = true;
                }
            }
        }
        for history in self.history.values_mut() {
            history.rename(renamed);
        }
        self.dirty = self
            .dirty
            .drain()
            .map(|path| renamed(&path).unwrap_or(path))
            .collect();
        if has_changed {
            self.commit(self.active);
        }
    }
}

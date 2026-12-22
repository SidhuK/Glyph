use std::collections::{HashMap, HashSet};

use super::super::session::{RestorableSession, SessionTab, SessionTabKind, WorkspaceSession};
use super::super::split_layout::SplitNode;
use super::history::NoteHistory;
use super::{TabContent, WorkspaceTabs};
use crate::rel_path::is_markdown_path;

impl WorkspaceTabs {
    pub fn restore(&mut self, restorable: &RestorableSession) -> bool {
        if self.revision != 0 {
            return false;
        }
        let session = &restorable.session;
        let layout = session
            .split_layout
            .clone()
            .filter(|_| restorable.is_full)
            .unwrap_or_default();
        let pane_ids: Vec<String> = layout.pane_ids().into_iter().map(str::to_string).collect();
        let fallback_pane_id = layout.first_pane_id().to_string();
        self.history = HashMap::new();
        self.add_session_tabs(&restorable.tabs, &pane_ids, &fallback_pane_id);
        let mut focused = None;
        for pane_id in &pane_ids {
            if !self.pane_has_tabs(pane_id) {
                let blank = self.create_tab(TabContent::Blank, pane_id);
                self.tabs.push(blank);
            }
            let target = session
                .active_tab_target_by_pane
                .get(pane_id)
                .and_then(Option::as_deref)
                .filter(|_| restorable.is_full);
            let active = self
                .tabs
                .iter()
                .find(|tab| {
                    tab.pane_id == *pane_id && target.is_some() && tab.content.target() == target
                })
                .map(|tab| tab.id)
                .or_else(|| self.first_tab_in_pane(pane_id));
            self.active_by_pane.insert(pane_id.clone(), active);
            let is_focused = match &session.focused_pane_id {
                Some(focused) if restorable.is_full => focused == pane_id,
                _ => *pane_id == fallback_pane_id,
            };
            if is_focused {
                focused = active;
            }
        }
        self.layout = layout;
        self.commit(focused);
        true
    }

    fn add_session_tabs(&mut self, tabs: &[SessionTab], pane_ids: &[String], fallback: &str) {
        let mut seen = HashSet::new();
        for saved in tabs {
            let pane_id = pane_ids
                .iter()
                .find(|pane_id| **pane_id == saved.pane_id)
                .map_or(fallback, String::as_str);
            let (content, key) = match saved.kind {
                SessionTabKind::File => (TabContent::File(saved.target.clone()), None),
                SessionTabKind::Special => {
                    (TabContent::Special(saved.target.clone()), Some(pane_id))
                }
            };
            if !seen.insert((key, &saved.target)) {
                continue;
            }
            let mut tab = self.create_tab(content, pane_id);
            tab.is_pinned = saved.is_pinned;
            if saved.kind == SessionTabKind::File && is_markdown_path(&saved.target) {
                self.history
                    .insert(tab.id, NoteHistory::starting_at(&saved.target));
            }
            self.tabs.push(tab);
        }
    }

    pub fn session(&self) -> WorkspaceSession {
        let mut seen = HashSet::new();
        let tabs: Vec<SessionTab> = self
            .tabs
            .iter()
            .filter_map(|tab| {
                let (kind, target) = match &tab.content {
                    TabContent::Blank => return None,
                    TabContent::File(target) => (SessionTabKind::File, target),
                    TabContent::Special(target) => (SessionTabKind::Special, target),
                };
                seen.insert((&tab.pane_id, target)).then(|| SessionTab {
                    kind,
                    target: target.clone(),
                    pane_id: tab.pane_id.clone(),
                    is_pinned: tab.is_pinned,
                })
            })
            .collect();
        WorkspaceSession {
            saved_at: chrono::Utc::now().timestamp_millis(),
            tabs,
            active_tab_target: self.active_target().map(str::to_string),
            active_tab_target_by_pane: self
                .panes()
                .into_iter()
                .map(|pane| {
                    let target = pane.active_tab.and_then(|tab| tab.content.target());
                    (pane.id.to_string(), target.map(str::to_string))
                })
                .collect(),
            focused_pane_id: Some(self.focused_pane_id().to_string()),
            split_layout: Some(SplitNode::clone(&self.layout)),
            ..WorkspaceSession::default()
        }
    }
}

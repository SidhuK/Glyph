use indexmap::IndexMap;
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::HashSet;

use super::split_layout::{SplitNode, PRIMARY_EDITOR_PANE_ID};
use super::ACTIVITY_TIMELINE_TAB_ID;
use crate::rel_path::{is_markdown_path, is_workspace_document_path, normalize_rel_path};
use crate::space_fs::read_write::paths::space_existing_files;
use crate::Core;

const SESSION_BY_SPACE: &str = "workspace.sessionBySpace";
const SESSION_VERSION: u32 = 1;
const MAX_SPECIAL_TARGET_LENGTH: usize = 120;
const LEGACY_ALL_DOCS_TAB_ID: &str = "__glyph_all_docs__";
const LEGACY_PINNED_DOCS_TAB_ID: &str = "__glyph_pinned_docs__";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionTabKind {
    File,
    Special,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionTab {
    pub kind: SessionTabKind,
    pub target: String,
    pub pane_id: String,
    pub is_pinned: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSession {
    pub(super) version: u32,
    pub saved_at: i64,
    pub tabs: Vec<SessionTab>,
    pub active_tab_target: Option<String>,
    pub active_tab_target_by_pane: IndexMap<String, Option<String>>,
    pub focused_pane_id: Option<String>,
    pub split_layout: Option<SplitNode>,
}

impl Default for WorkspaceSession {
    fn default() -> Self {
        Self {
            version: SESSION_VERSION,
            saved_at: 0,
            tabs: Vec::new(),
            active_tab_target: None,
            active_tab_target_by_pane: IndexMap::new(),
            focused_pane_id: None,
            split_layout: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RestorableSession {
    pub session: WorkspaceSession,
    pub tabs: Vec<SessionTab>,
    pub is_full: bool,
}

impl RestorableSession {
    pub fn visible_note_paths(&self) -> Vec<&str> {
        let mut paths: Vec<&str> = Vec::new();
        let targets = std::iter::once(&self.session.active_tab_target)
            .chain(self.session.active_tab_target_by_pane.values())
            .flatten();
        for target in targets {
            let is_open_note = is_markdown_path(target)
                && self
                    .tabs
                    .iter()
                    .any(|tab| tab.kind == SessionTabKind::File && tab.target == *target);
            if is_open_note && !paths.contains(&target.as_str()) {
                paths.push(target);
            }
        }
        paths
    }
}

fn special_target(target: &str) -> Option<&str> {
    match target {
        LEGACY_PINNED_DOCS_TAB_ID => None,
        LEGACY_ALL_DOCS_TAB_ID => Some(ACTIVITY_TIMELINE_TAB_ID),
        target => Some(target),
    }
}

fn session_tab(value: &Value, seen: &mut HashSet<String>) -> Option<SessionTab> {
    let text = |key: &str| value.get(key).and_then(Value::as_str);
    let raw_target = text("target")?;
    let pane_id = text("paneId")
        .map(str::trim)
        .filter(|pane_id| !pane_id.is_empty())
        .unwrap_or(PRIMARY_EDITOR_PANE_ID);
    let (kind, target) = match text("kind")? {
        "file" => {
            let target = normalize_rel_path(raw_target);
            if !is_workspace_document_path(&target) || !seen.insert(format!("file\0{target}")) {
                return None;
            }
            (SessionTabKind::File, target)
        }
        "special" => {
            let target = special_target(raw_target.trim())
                .filter(|target| !target.is_empty())
                .filter(|target| target.encode_utf16().count() <= MAX_SPECIAL_TARGET_LENGTH)?;
            (SessionTabKind::Special, target.to_string())
        }
        _ => return None,
    };
    seen.insert(format!("{pane_id}\0{target}"))
        .then(|| SessionTab {
            kind,
            target,
            pane_id: pane_id.to_string(),
            is_pinned: value.get("isPinned").and_then(Value::as_bool) == Some(true),
        })
}

pub(super) fn session_from(value: &Value) -> Option<WorkspaceSession> {
    if value.get("version")?.as_f64() != Some(SESSION_VERSION.into()) {
        return None;
    }
    let mut seen = HashSet::new();
    let tabs: Vec<SessionTab> = value
        .get("tabs")?
        .as_array()?
        .iter()
        .filter_map(|tab| session_tab(tab, &mut seen))
        .collect();
    let text = |key: &str| value.get(key).and_then(Value::as_str);
    let split_layout = value.get("splitLayout").and_then(SplitNode::from_json);
    let layout = split_layout.clone().unwrap_or_default();
    let pane_ids = layout.pane_ids();
    let active_tab_target = text("activeTabTarget")
        .and_then(special_target)
        .filter(|target| tabs.iter().any(|tab| tab.target == *target))
        .map(str::to_string);
    let active_tab_target_by_pane = pane_ids
        .iter()
        .map(|pane_id| {
            let target = value
                .get("activeTabTargetByPane")
                .and_then(|targets| targets.get(pane_id)?.as_str())
                .and_then(special_target)
                .filter(|target| {
                    tabs.iter()
                        .any(|tab| tab.pane_id == *pane_id && tab.target == *target)
                })
                .map(str::to_string);
            (pane_id.to_string(), target)
        })
        .collect();
    let focused_pane_id = text("focusedPaneId")
        .filter(|pane_id| pane_ids.contains(pane_id))
        .map(str::to_string);
    let saved_at = value
        .get("savedAt")
        .and_then(Value::as_f64)
        .map_or(0, |saved_at| saved_at.floor() as i64);
    Some(WorkspaceSession {
        version: SESSION_VERSION,
        saved_at,
        tabs,
        active_tab_target,
        active_tab_target_by_pane,
        focused_pane_id,
        split_layout,
    })
}

pub fn workspace_session_load(core: &Core, space_path: &str) -> Option<WorkspaceSession> {
    core.settings()
        .get(SESSION_BY_SPACE)?
        .as_object()?
        .iter()
        .find(|(path, _)| path.trim() == space_path)
        .and_then(|(_, session)| session_from(session))
}

pub fn workspace_session_save(
    core: &Core,
    space_path: &str,
    session: &WorkspaceSession,
) -> Result<(), String> {
    let session = serde_json::to_value(session).map_err(|error| error.to_string())?;
    let session = session_from(&session)
        .ok_or_else(|| "Invalid workspace session snapshot".to_string())
        .and_then(|session| serde_json::to_value(session).map_err(|error| error.to_string()))?;
    core.settings().update(|entries| {
        let mut sessions = match entries.remove(SESSION_BY_SPACE) {
            Some(Value::Object(sessions)) => sessions,
            _ => Map::new(),
        };
        sessions.insert(space_path.to_string(), session);
        entries.insert(SESSION_BY_SPACE.to_string(), Value::Object(sessions));
        Ok(())
    })
}

pub fn restorable_workspace_session(
    core: &Core,
    window: &str,
    space_path: &str,
    resume_last_session: bool,
) -> Result<Option<RestorableSession>, String> {
    let Some(session) = workspace_session_load(core, space_path) else {
        return Ok(None);
    };
    let mut tabs = session.tabs.clone();
    tabs.retain(|tab| resume_last_session || tab.is_pinned);
    if tabs.is_empty() && !(resume_last_session && session.split_layout.is_some()) {
        return Ok(None);
    }
    let files: Vec<String> = tabs
        .iter()
        .filter(|tab| tab.kind == SessionTabKind::File)
        .map(|tab| tab.target.clone())
        .collect();
    if !files.is_empty() {
        let existing: HashSet<String> = space_existing_files(core, window, files)?
            .into_iter()
            .collect();
        tabs.retain(|tab| tab.kind == SessionTabKind::Special || existing.contains(&tab.target));
    }
    let can_restore = !tabs.is_empty() || (resume_last_session && session.split_layout.is_some());
    Ok(can_restore.then_some(RestorableSession {
        session,
        tabs,
        is_full: resume_last_session,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestCore;
    use serde_json::json;

    #[test]
    fn saves_normalized_sessions_per_space() {
        let core = TestCore::new();
        let saved = json!({
            "version": 1,
            "savedAt": 123.5,
            "tabs": [
                {"kind": "file", "target": "Notes/A.md", "paneId": "editor-pane-primary", "isPinned": true},
                {"kind": "special", "target": "all-docs", "paneId": "editor-pane-primary", "isPinned": false},
            ],
            "activeTabTarget": "all-docs",
            "activeTabTargetByPane": {"editor-pane-primary": "all-docs"},
            "focusedPaneId": "editor-pane-primary",
            "splitLayout": {"type": "pane", "paneId": "editor-pane-primary"},
        });
        core.store(SESSION_BY_SPACE, json!({"/other": {"version": 9}}));
        workspace_session_save(&core, "/tmp/space", &session_from(&saved).unwrap()).unwrap();

        let stored = core.settings().get(SESSION_BY_SPACE).unwrap();
        let mut expected = saved;
        expected["savedAt"] = json!(123);
        assert_eq!(stored["/tmp/space"], expected);
        assert_eq!(stored["/other"], json!({"version": 9}));
        let loaded = workspace_session_load(&core, "/tmp/space").unwrap();
        assert_eq!(serde_json::to_value(loaded).unwrap(), expected);
    }

    #[test]
    fn normalizes_malformed_saved_sessions() {
        let core = TestCore::new();
        core.store(
            SESSION_BY_SPACE,
            json!({"/tmp/space": {
                "version": 1,
                "savedAt": null,
                "tabs": [
                    {"kind": "file", "target": "Notes/A.md"},
                    {"kind": "special", "target": "Notes/A.md"},
                    {"kind": "file", "target": "Notes/B.markdown"},
                    {"kind": "file", "target": "Notes/C.txt"},
                    {"kind": "unknown", "target": "Notes/D.md"},
                    {"kind": "special", "target": "x".repeat(121)},
                    {"kind": "special", "target": "__glyph_pinned_docs__"},
                    {"kind": "special", "target": "all-docs"},
                ],
                "activeTabTarget": "missing",
            }}),
        );
        assert_eq!(workspace_session_load(&core, "/tmp/missing"), None);
        let session = workspace_session_load(&core, "/tmp/space").unwrap();
        let targets: Vec<&str> = session.tabs.iter().map(|tab| tab.target.as_str()).collect();
        assert_eq!(targets, ["Notes/A.md", "Notes/B.markdown", "all-docs"]);
        assert!(session
            .tabs
            .iter()
            .all(|tab| tab.pane_id == PRIMARY_EDITOR_PANE_ID && !tab.is_pinned));
        assert_eq!(session.saved_at, 0);
        assert_eq!(session.active_tab_target, None);
        assert_eq!(
            session.active_tab_target_by_pane[PRIMARY_EDITOR_PANE_ID],
            None
        );
        assert_eq!(session.focused_pane_id, None);
        assert_eq!(session.split_layout, None);
    }

    #[test]
    fn restores_only_files_that_still_exist() {
        let core = TestCore::new();
        let root = core.open_space("main");
        std::fs::write(root.join("a.md"), "a").unwrap();
        let session = session_from(&json!({
            "version": 1,
            "tabs": [
                {"kind": "file", "target": "a.md", "isPinned": true},
                {"kind": "file", "target": "gone.md"},
                {"kind": "special", "target": "__glyph_all_docs__"},
            ],
            "activeTabTarget": "a.md",
        }))
        .unwrap();
        let space = root.to_string_lossy();
        workspace_session_save(&core, &space, &session).unwrap();
        let restore = |resume| {
            restorable_workspace_session(&core, "main", &space, resume)
                .unwrap()
                .unwrap()
        };
        let full = restore(true);
        let targets: Vec<&str> = full.tabs.iter().map(|tab| tab.target.as_str()).collect();
        assert_eq!(targets, ["a.md", ACTIVITY_TIMELINE_TAB_ID]);
        assert_eq!(full.visible_note_paths(), ["a.md"]);
        assert_eq!(restore(false).tabs.len(), 1);
    }
}

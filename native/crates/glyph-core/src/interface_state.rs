use std::path::PathBuf;
use std::sync::Mutex;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::io_atomic::write_atomic;
use crate::Core;

const INTERFACE_STATE_FILE: &str = "interface-state.json";
const UNREADABLE_FILE: &str = "interface-state.unreadable.json";
const INTERFACE_STATE_VERSION: u32 = 1;
const MAX_RECENT_ICONS: usize = 16;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct WindowFrame {
    pub x: f64,
    pub y: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(default)]
pub struct QuickNoteDraft {
    pub note: String,
    pub task: String,
    pub description: String,
    pub due: Option<String>,
    pub priority: Option<u8>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelWidths {
    pub sidebar: f64,
    pub right_panel: f64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InterfaceState {
    version: u32,
    #[serde(default)]
    pub selected_database_id: Option<String>,
    #[serde(default)]
    pub selected_view_ids: IndexMap<String, String>,
    #[serde(default)]
    pub recent_icon_ids: Vec<String>,
    #[serde(default)]
    pub window_frames: IndexMap<String, WindowFrame>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel_widths: Option<PanelWidths>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub canvas_hint_seen_spaces: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quick_note_draft: Option<QuickNoteDraft>,
    #[serde(flatten)]
    other: Map<String, Value>,
}

impl Default for InterfaceState {
    fn default() -> Self {
        Self {
            version: INTERFACE_STATE_VERSION,
            selected_database_id: None,
            selected_view_ids: IndexMap::new(),
            recent_icon_ids: Vec::new(),
            window_frames: IndexMap::new(),
            panel_widths: None,
            canvas_hint_seen_spaces: Vec::new(),
            quick_note_draft: None,
            other: Map::new(),
        }
    }
}

impl InterfaceState {
    pub fn remember_icon(&mut self, icon_id: &str) {
        self.recent_icon_ids.retain(|known| known != icon_id);
        self.recent_icon_ids.insert(0, icon_id.to_string());
        self.recent_icon_ids.truncate(MAX_RECENT_ICONS);
    }

    pub fn hide_canvas_hint(&mut self, space: &str) {
        if !self
            .canvas_hint_seen_spaces
            .iter()
            .any(|seen| seen == space)
        {
            self.canvas_hint_seen_spaces.push(space.to_string());
        }
    }

    pub fn select_view(&mut self, database_id: &str, view_id: Option<&str>) {
        match view_id {
            Some(view_id) => {
                self.selected_view_ids
                    .insert(database_id.to_string(), view_id.to_string());
            }
            None => {
                self.selected_view_ids.shift_remove(database_id);
            }
        }
    }
}

enum StateError {
    Unreadable(String),
    Refused(String),
}

impl From<StateError> for String {
    fn from(error: StateError) -> Self {
        match error {
            StateError::Unreadable(message) | StateError::Refused(message) => message,
        }
    }
}

pub struct InterfaceStateStore {
    path: PathBuf,
    write_lock: Mutex<()>,
}

impl InterfaceStateStore {
    pub(crate) fn new(config_dir: &std::path::Path) -> Self {
        Self {
            path: config_dir.join(INTERFACE_STATE_FILE),
            write_lock: Mutex::new(()),
        }
    }

    fn read(&self) -> Result<InterfaceState, StateError> {
        let bytes = match std::fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(InterfaceState::default());
            }
            Err(error) => return Err(StateError::Refused(error.to_string())),
        };
        let state: InterfaceState = serde_json::from_slice(&bytes)
            .map_err(|error| StateError::Unreadable(error.to_string()))?;
        if state.version > INTERFACE_STATE_VERSION {
            return Err(StateError::Refused(format!(
                "unsupported interface state version {}",
                state.version
            )));
        }
        Ok(state)
    }

    fn read_or_set_aside(&self) -> Result<InterfaceState, String> {
        let error = match self.read() {
            Err(StateError::Unreadable(error)) => error,
            read => return read.map_err(String::from),
        };
        let aside = self.path.with_file_name(UNREADABLE_FILE);
        tracing::warn!(%error, path = %aside.display(), "set an unreadable interface state aside");
        std::fs::rename(&self.path, aside).map_err(|error| error.to_string())?;
        Ok(InterfaceState::default())
    }

    fn update(&self, change: impl FnOnce(&mut InterfaceState)) -> Result<(), String> {
        let _guard = self
            .write_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let previous = self.read_or_set_aside()?;
        let mut state = previous.clone();
        change(&mut state);
        if state == previous {
            return Ok(());
        }
        let bytes = serde_json::to_vec_pretty(&state).map_err(|error| error.to_string())?;
        write_atomic(&self.path, &bytes).map_err(|error| error.to_string())
    }
}

pub fn interface_state_load(core: &Core) -> Result<InterfaceState, String> {
    core.interface_state().read().map_err(String::from)
}

pub fn interface_state_update(
    core: &Core,
    change: impl FnOnce(&mut InterfaceState),
) -> Result<(), String> {
    core.interface_state().update(change)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestCore;

    #[test]
    fn remembers_choices_between_reads() {
        let core = TestCore::new();
        assert_eq!(
            interface_state_load(&core).unwrap(),
            InterfaceState::default()
        );
        for icon in 0..20 {
            interface_state_update(&core, |state| state.remember_icon(&format!("i{icon}")))
                .unwrap();
        }
        interface_state_update(&core, |state| {
            state.remember_icon("i10");
            state.select_view("db", Some("board"));
            state.panel_widths = Some(PanelWidths {
                sidebar: 300.0,
                right_panel: 340.0,
            });
        })
        .unwrap();
        let state = interface_state_load(&core).unwrap();
        assert_eq!(state.recent_icon_ids.len(), MAX_RECENT_ICONS);
        assert_eq!(state.recent_icon_ids[..2], ["i10", "i19"]);
        assert_eq!(state.selected_view_ids["db"], "board");
        assert_eq!(state.panel_widths.unwrap().sidebar, 300.0);
    }

    #[test]
    fn a_quick_note_draft_and_an_automatic_window_size_are_kept() {
        let core = TestCore::new();
        let draft = QuickNoteDraft {
            note: "Milk\n".into(),
            due: Some("2026-12-24".into()),
            ..QuickNoteDraft::default()
        };
        let frame = WindowFrame {
            x: 10.0,
            y: 20.0,
            width: None,
            height: None,
        };
        let written = draft.clone();
        interface_state_update(&core, |state| {
            state.quick_note_draft = Some(written);
            state.window_frames.insert("quick-note".into(), frame);
        })
        .unwrap();
        let state = interface_state_load(&core).unwrap();
        assert_eq!(state.quick_note_draft, Some(draft));
        assert_eq!(state.window_frames["quick-note"], frame);
    }

    #[test]
    fn keeps_fields_it_does_not_know_and_refuses_newer_files() {
        let core = TestCore::new();
        let path = core.config_dir().join(INTERFACE_STATE_FILE);
        std::fs::write(&path, r#"{"version":1,"later":{"a":1}}"#).unwrap();
        interface_state_update(&core, |state| state.remember_icon("star")).unwrap();
        let saved: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["later"]["a"], 1);
        std::fs::write(&path, r#"{"version":2}"#).unwrap();
        assert!(interface_state_update(&core, |state| state.remember_icon("x")).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), r#"{"version":2}"#);
    }

    #[test]
    fn an_unreadable_file_is_set_aside_and_saving_goes_on() {
        let core = TestCore::new();
        let path = core.config_dir().join(INTERFACE_STATE_FILE);
        for broken in ["", "[]", r#"{"version":1,"panelWidths":{}}"#] {
            std::fs::write(&path, broken).unwrap();
            assert!(interface_state_load(&core).is_err());
            interface_state_update(&core, |state| state.remember_icon("star")).unwrap();
            assert_eq!(
                interface_state_load(&core).unwrap().recent_icon_ids,
                ["star"]
            );
            let aside = std::fs::read_to_string(path.with_file_name(UNREADABLE_FILE)).unwrap();
            assert_eq!(aside, broken);
        }
    }
}

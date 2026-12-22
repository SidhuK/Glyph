use serde_json::Value;

use crate::ai_rig::types::{AiStoredToolEvent, AiToolEvent};

const TEXT_JOIN_WINDOW_MS: u64 = 900;
const MAX_JOINED_TEXT_LENGTH: usize = 6000;
const UNNAMED_TOOL: &str = "tool";

#[derive(Clone, Debug, PartialEq)]
pub enum TimelineEntry {
    Text { text: String, at_ms: u64 },
    Citation { payload: Option<Value> },
    ToolFailed { tool: String, at_ms: u64 },
}

#[derive(Clone, Debug, Default)]
pub struct Timeline {
    entries: Vec<TimelineEntry>,
    active_tools: Vec<String>,
}

impl Timeline {
    pub fn from_stored(events: &[AiStoredToolEvent]) -> Self {
        let entries = events
            .iter()
            .filter(|event| event.phase == "result")
            .map(|event| TimelineEntry::Citation {
                payload: event.payload.clone(),
            })
            .collect();
        Self {
            entries,
            active_tools: Vec::new(),
        }
    }

    pub fn entries(&self) -> &[TimelineEntry] {
        &self.entries
    }

    pub fn active_tools(&self) -> &[String] {
        &self.active_tools
    }

    pub(super) fn finish_tools(&mut self) {
        self.active_tools.clear();
    }

    pub(super) fn add_text(&mut self, delta: &str, now_ms: u64) {
        if delta.is_empty() {
            return;
        }
        if let Some(TimelineEntry::Text { text, at_ms }) = self.entries.last_mut() {
            let is_recent = now_ms.saturating_sub(*at_ms) <= TEXT_JOIN_WINDOW_MS;
            if is_recent && text.len() < MAX_JOINED_TEXT_LENGTH {
                text.push_str(delta);
                *at_ms = now_ms;
                return;
            }
        }
        self.entries.push(TimelineEntry::Text {
            text: delta.to_string(),
            at_ms: now_ms,
        });
    }

    pub(super) fn add_tool(&mut self, event: &AiToolEvent, now_ms: u64) {
        let tool = match event.tool.trim() {
            "" => UNNAMED_TOOL,
            tool => tool,
        };
        match event.phase.as_str() {
            "result" => {
                self.active_tools.retain(|active| active != tool);
                self.entries.push(TimelineEntry::Citation {
                    payload: event.payload.clone(),
                });
            }
            "error" => {
                self.active_tools.retain(|active| active != tool);
                self.entries.push(TimelineEntry::ToolFailed {
                    tool: tool.to_string(),
                    at_ms: if event.at_ms > 0 { event.at_ms } else { now_ms },
                });
            }
            _ if self.active_tools.iter().any(|active| active == tool) => {}
            _ => self.active_tools.push(tool.to_string()),
        }
    }
}

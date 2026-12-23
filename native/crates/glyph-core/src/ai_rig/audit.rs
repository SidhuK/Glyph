use crate::{glyph_paths, io_atomic};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use tracing::warn;

use super::helpers::{derive_chat_title, now_ms};
use super::types::{AiChatRequest, AiMessage, AiProfile, AiStoredToolEvent};

pub fn audit_log_path(space_root: &Path, job_id: &str) -> Result<PathBuf, String> {
    let base = glyph_paths::ensure_glyph_cache_dir(space_root)?;
    let dir = base.join("ai");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join(format!("{job_id}.json")))
}

pub fn history_log_path(space_root: &Path, job_id: &str) -> Result<PathBuf, String> {
    let dir = glyph_paths::ensure_ai_history_dir(space_root)?;
    Ok(dir.join(format!("{job_id}.json")))
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    format!("{}…(truncated)", &s[..s.floor_char_boundary(max)])
}

pub struct ChatLog {
    pub space_root: PathBuf,
    pub job_id: String,
    pub history_id: String,
    pub profile: AiProfile,
    pub request: AiChatRequest,
}

pub struct Answer {
    pub text: String,
    pub title: Option<String>,
    pub is_cut_off: bool,
    pub tool_events: Vec<AiStoredToolEvent>,
}

impl ChatLog {
    pub async fn save(self: &Arc<Self>, answer: Answer) {
        let log = self.clone();
        let saved = tokio::task::spawn_blocking(move || write_audit_log(&log, &answer)).await;
        match saved {
            Ok(Ok(())) => {}
            Ok(Err(error)) => warn!(%error, "Chat history write failed"),
            Err(error) => warn!(%error, "Chat history write stopped"),
        }
    }
}

fn write_audit_log(log: &ChatLog, answer: &Answer) -> Result<(), String> {
    let created_at_ms = now_ms();
    let path = audit_log_path(&log.space_root, &log.job_id)?;

    let response_truncated = truncate(&answer.text, 80_000);
    let context_truncated = log.request.context.as_deref().map(|s| truncate(s, 30_000));
    let payload = serde_json::json!({
        "job_id": log.job_id,
        "created_at_ms": created_at_ms,
        "profile": {
            "id": log.profile.id,
            "name": log.profile.name,
            "provider": log.profile.provider,
            "model": log.profile.model,
            "base_url": log.profile.base_url,
        },
        "request": {
            "profile_id": log.request.profile_id,
            "messages": log.request.messages,
            "context_manifest": log.request.context_manifest,
            "context": context_truncated,
        },
        "response": response_truncated,
        "cancelled": answer.is_cut_off,
        "tool_events": answer.tool_events,
        "outcome": null
    });
    let audited = write_json(&path, &payload);
    write_chat_history(log, answer, &response_truncated, created_at_ms).and(audited)
}

fn write_json(path: &Path, payload: &serde_json::Value) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(payload).map_err(|error| error.to_string())?;
    io_atomic::write_atomic(path, &bytes).map_err(|error| error.to_string())
}

fn write_chat_history(
    log: &ChatLog,
    answer: &Answer,
    response: &str,
    created_at_ms: u64,
) -> Result<(), String> {
    let path = history_log_path(&log.space_root, &log.history_id)?;

    let mut messages: Vec<AiMessage> = log
        .request
        .messages
        .iter()
        .filter(|message| message.role != "system")
        .cloned()
        .collect();
    if !response.trim().is_empty() {
        messages.push(AiMessage {
            role: "assistant".to_string(),
            content: response.to_string(),
            context: None,
        });
    }
    let title = answer
        .title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| derive_chat_title(&messages));

    let payload = serde_json::json!({
        "version": 1,
        "job_id": log.history_id,
        "title": title,
        "created_at_ms": created_at_ms,
        "cancelled": answer.is_cut_off,
        "profile": {
            "id": log.profile.id,
            "name": log.profile.name,
            "provider": log.profile.provider,
            "model": log.profile.model,
        },
        "messages": messages,
        "tool_events": answer.tool_events,
    });
    write_json(&path, &payload)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_reply_is_cut_between_letters() {
        assert_eq!(truncate("aéé", 2), "a…(truncated)");
        assert_eq!(truncate("aé", 3), "aé");
    }
}

use crate::{events::CoreEvent, net::validate_url_host, settings::SettingsChange, Core};
use tracing::warn;

use crate::space::SpaceState;

use super::audit::{Answer, ChatLog};
use super::helpers::{parse_base_url, split_system_and_messages};
use super::local_secrets;
use super::outcome::{RunFailure, RunResult};
use super::runtime;
use super::store::{
    ensure_default_profiles, read_store, store_path_for_space, write_store, AiStore,
};
use super::types::{
    AiAssistantMode, AiChatRequest, AiChatStartResult, AiDoneEvent, AiErrorEvent, AiMessage,
    AiProfile,
};
use std::{path::PathBuf, sync::Arc};
use tokio_util::sync::CancellationToken;

const CHAT_NAMING_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(45);
const CHAT_NAMING_CLEANUP_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

fn is_transient_ai_error(message: &str) -> bool {
    let msg = message.to_lowercase();
    msg.contains("internal server error")
        || msg.contains("\"internal_error\"")
        || msg.contains("status code 500")
        || msg.contains("temporarily unavailable")
        || msg.contains("upstream")
        || msg.contains("timeout")
}

fn normalized_store_for_space(
    core: &Core,
    space_root: Option<&std::path::Path>,
) -> Result<AiStore, String> {
    let path = store_path_for_space(core, space_root)?;
    let mut store = read_store(&path)?;
    ensure_default_profiles(&mut store);
    let _ = write_store(&path, &store);
    Ok(store)
}

fn emit_profiles_updated(core: &Core) {
    core.emit(CoreEvent::AiProfilesUpdated);
}

fn ai_space_root(space_state: &SpaceState, window: &str) -> Result<PathBuf, String> {
    space_state
        .root_for_window(window)
        .map_err(|_| "Open a space to manage AI settings".to_string())
}

pub fn ai_profiles_list(core: &Core, window: &str) -> Result<Vec<AiProfile>, String> {
    let space_root = ai_space_root(core.space(), window)?;
    let store = normalized_store_for_space(core, Some(&space_root))?;
    Ok(store.profiles)
}

pub fn ai_active_profile_get(core: &Core, window: &str) -> Result<Option<String>, String> {
    let space_root = ai_space_root(core.space(), window)?;
    let store = normalized_store_for_space(core, Some(&space_root))?;
    Ok(store
        .active_profile_id
        .or_else(|| store.profiles.first().map(|p| p.id.clone())))
}

pub fn ai_active_profile_set(core: &Core, window: &str, id: Option<String>) -> Result<(), String> {
    let space_root = ai_space_root(core.space(), window)?;
    let path = store_path_for_space(core, Some(&space_root))?;
    let mut store = normalized_store_for_space(core, Some(&space_root))?;
    store.active_profile_id = id.filter(|candidate| {
        store
            .profiles
            .iter()
            .any(|profile| profile.id == *candidate)
    });
    write_store(&path, &store)?;
    emit_profiles_updated(core);
    Ok(())
}

pub fn ai_profile_upsert(
    core: &Core,
    window: &str,
    profile: AiProfile,
) -> Result<AiProfile, String> {
    let space_root = ai_space_root(core.space(), window)?;
    let path = store_path_for_space(core, Some(&space_root))?;
    let mut store = normalized_store_for_space(core, Some(&space_root))?;

    let mut next = profile;
    next.id = next.provider.key().to_string();
    next.name = next.provider.display_name().to_string();

    let base_url = parse_base_url(&next)?;
    validate_url_host(&base_url, next.allow_private_hosts)?;

    let mut replaced = false;
    for p in &mut store.profiles {
        if p.provider.key() == next.provider.key() {
            *p = next.clone();
            replaced = true;
            break;
        }
    }
    if !replaced {
        store.profiles.push(next.clone());
    }
    if store.active_profile_id.is_none() {
        store.active_profile_id = Some(next.id.clone());
    }
    write_store(&path, &store)?;
    emit_profiles_updated(core);
    core.emit(SettingsChange {
        space_path: Some(space_root.to_string_lossy().into_owned()),
        keys: Vec::new(),
    });
    Ok(next)
}

pub fn ai_secret_set(
    core: &Core,
    window: &str,
    profile_id: String,
    api_key: String,
) -> Result<(), String> {
    let root = core
        .space()
        .root_for_window(window)
        .map_err(|_| "Open a space to store API keys locally".to_string())?;
    let _ = normalized_store_for_space(core, Some(&root))?;
    local_secrets::secret_set(&root, &profile_id, api_key.trim())
}

pub fn ai_secret_clear(core: &Core, window: &str, profile_id: String) -> Result<(), String> {
    let root = core
        .space()
        .root_for_window(window)
        .map_err(|_| "Open a space to manage API keys".to_string())?;
    let _ = normalized_store_for_space(core, Some(&root))?;
    local_secrets::secret_clear(&root, &profile_id)
}

pub fn ai_secret_status(core: &Core, window: &str, profile_id: String) -> Result<bool, String> {
    let root = match core.space().root_for_window(window) {
        Ok(root) => root,
        Err(_) => return Ok(false),
    };
    let _ = normalized_store_for_space(core, Some(&root))?;
    local_secrets::secret_status(&root, &profile_id)
}

pub fn ai_chat_start(
    core: &Core,
    window: &str,
    mut request: AiChatRequest,
) -> Result<AiChatStartResult, String> {
    let job_id = uuid::Uuid::new_v4().to_string();
    let history_id = request
        .thread_id
        .as_deref()
        .and_then(|id| {
            let trimmed = id.trim();
            if trimmed.is_empty() {
                None
            } else if uuid::Uuid::parse_str(trimmed).is_ok() {
                Some(trimmed.to_string())
            } else {
                None
            }
        })
        .unwrap_or_else(|| job_id.clone());
    let cancel = core.ai().register(&job_id);

    if !request.audit {
        request.audit = true;
    }

    let space_root = ai_space_root(core.space(), window)?;
    let store = normalized_store_for_space(core, Some(&space_root))?;

    let profile = store
        .profiles
        .iter()
        .find(|p| p.id == request.profile_id)
        .cloned()
        .ok_or_else(|| "unknown profile".to_string())?;
    if profile.model.trim().is_empty()
        && !matches!(
            profile.provider,
            super::types::AiProviderKind::CodexChatgpt
                | super::types::AiProviderKind::ClaudeCode
                | super::types::AiProviderKind::Cursor
                | super::types::AiProviderKind::Grok
                | super::types::AiProviderKind::Opencode
                | super::types::AiProviderKind::Pi
        )
    {
        return Err("Model not set for this profile".to_string());
    }

    let api_key = local_secrets::secret_get(&space_root, &profile.id)?;
    let task_core = core.clone();
    let job_id_for_task = job_id.clone();
    let window_label = window.to_string();

    core.spawn(async move {
        let ai_state_for_task = task_core.ai();

        let log = Arc::new(ChatLog {
            space_root: space_root.clone(),
            job_id: job_id_for_task.clone(),
            history_id,
            profile: profile.clone(),
            request: request.clone(),
        });
        let (system, messages) =
            split_system_and_messages(request.messages.clone(), request.context.clone());

        let mut result = run_request(
            &cancel,
            &task_core,
            &job_id_for_task,
            &profile,
            api_key.as_deref(),
            &system,
            &messages,
            &request.mode,
            Some(space_root.as_path()),
            &window_label,
            request.thread_id.as_deref(),
        )
        .await;
        if let Err(failure) = &result {
            let has_output = failure.has_output() || ai_state_for_task.has_replied(&job_id_for_task);
            if !cancel.is_cancelled() && !has_output && is_transient_ai_error(&failure.message) {
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                result = run_request(
                    &cancel,
                    &task_core,
                    &job_id_for_task,
                    &profile,
                    api_key.as_deref(),
                    &system,
                    &messages,
                    &request.mode,
                    Some(space_root.as_path()),
                    &window_label,
                    request.thread_id.as_deref(),
                )
                .await;
            }
        }

        match result {
            Ok((full, cancelled, tool_events)) => {
                let title = if cancelled || cancel.is_cancelled() {
                    None
                } else {
                    let naming_cancel = cancel.child_token();
                    let naming = runtime::generate_chat_title(
                        &profile,
                        api_key.as_deref(),
                        &request,
                        &full,
                        &task_core,
                        &naming_cancel,
                        &space_root,
                    );
                    tokio::pin!(naming);
                    tokio::select! {
                        result = &mut naming => result.map_err(|_| {
                            warn!(job_id = %job_id_for_task, "Chat naming failed");
                        }).ok(),
                        _ = tokio::time::sleep(CHAT_NAMING_TIMEOUT) => {
                            naming_cancel.cancel();
                            let _ = tokio::time::timeout(CHAT_NAMING_CLEANUP_TIMEOUT, &mut naming).await;
                            warn!(job_id = %job_id_for_task, "Chat naming timed out");
                            None
                        }
                    }
                };
                let answer = Answer {
                    text: full,
                    title,
                    is_cut_off: cancelled,
                    tool_events,
                };
                log.save(answer).await;
                task_core.emit(AiDoneEvent {
                        job_id: job_id_for_task.clone(),
                        cancelled,
                    });
                ai_state_for_task.finish(&job_id_for_task);
            }
            Err(failure) => {
                if failure.has_output() {
                    let answer = Answer {
                        text: failure.reply,
                        title: None,
                        is_cut_off: true,
                        tool_events: failure.tool_events,
                    };
                    log.save(answer).await;
                }
                task_core.emit(AiErrorEvent {
                    job_id: job_id_for_task.clone(),
                    message: failure.message,
                });
                ai_state_for_task.finish(&job_id_for_task);
            }
        }
    });

    Ok(AiChatStartResult { job_id })
}

pub fn ai_chat_cancel(core: &Core, job_id: String) -> Result<(), String> {
    core.ai().cancel(&job_id);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn run_request(
    cancel: &CancellationToken,
    core: &Core,
    job_id: &str,
    profile: &AiProfile,
    api_key: Option<&str>,
    system: &str,
    messages: &[AiMessage],
    mode: &AiAssistantMode,
    space_root: Option<&std::path::Path>,
    window_label: &str,
    thread_id: Option<&str>,
) -> RunResult {
    if matches!(profile.provider, super::types::AiProviderKind::CodexChatgpt) {
        return crate::ai_codex::chat::run_with_codex(
            cancel, core, job_id, profile, system, messages, mode, space_root, thread_id,
        )
        .await
        .map_err(RunFailure::from);
    }
    if matches!(profile.provider, super::types::AiProviderKind::Opencode) {
        return crate::ai_opencode::run_with_opencode(
            cancel, core, job_id, profile, system, messages, mode, space_root,
        )
        .await
        .map_err(RunFailure::from);
    }
    if matches!(profile.provider, super::types::AiProviderKind::ClaudeCode) {
        return crate::ai_claude_code::run_with_claude_code(
            cancel, core, job_id, profile, system, messages, mode, space_root,
        )
        .await
        .map_err(RunFailure::from);
    }
    if matches!(profile.provider, super::types::AiProviderKind::Cursor) {
        return crate::ai_cursor::run_with_cursor(
            cancel, core, job_id, profile, system, messages, mode, space_root,
        )
        .await
        .map_err(RunFailure::from);
    }
    if matches!(profile.provider, super::types::AiProviderKind::Grok) {
        return crate::ai_grok::run_with_grok(
            cancel, core, job_id, profile, system, messages, mode, space_root,
        )
        .await
        .map_err(RunFailure::from);
    }
    if matches!(profile.provider, super::types::AiProviderKind::Pi) {
        return crate::ai_pi::run_with_pi(
            cancel, core, job_id, profile, system, messages, space_root,
        )
        .await
        .map_err(RunFailure::from);
    }

    runtime::run_with_rig(
        cancel,
        core,
        job_id,
        profile,
        api_key,
        system,
        messages,
        mode,
        space_root,
        window_label,
    )
    .await
}

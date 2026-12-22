use crate::Core;
use serde_json::Value;
use std::time::Duration;

use super::state::CodexNotification;

pub async fn rpc_call(
    core: Core,
    method: &str,
    params: Value,
    timeout: Duration,
) -> Result<Value, String> {
    let method = method.to_string();
    tokio::task::spawn_blocking(move || {
        let state = core.codex();
        state.call(&method, params, timeout)
    })
    .await
    .map_err(|error| format!("codex RPC task failed: {error}"))?
}

pub async fn latest_seq(core: Core) -> Result<u64, String> {
    tokio::task::spawn_blocking(move || {
        let state = core.codex();
        state.latest_notification_seq()
    })
    .await
    .map_err(|error| format!("codex notification task failed: {error}"))?
}

pub async fn wait_notification_after(
    core: Core,
    after_seq: u64,
    timeout: Duration,
) -> Result<Option<CodexNotification>, String> {
    tokio::task::spawn_blocking(move || {
        let state = core.codex();
        state.wait_notification_after(after_seq, timeout)
    })
    .await
    .map_err(|error| format!("codex notification task failed: {error}"))?
}

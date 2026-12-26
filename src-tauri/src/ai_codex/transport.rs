use serde_json::Value;
use std::time::Duration;
use tauri::{AppHandle, Manager};

use super::state::{CodexNotification, CodexState};

pub struct NotificationListener {
    app: AppHandle,
}

impl NotificationListener {
    pub fn start(app: AppHandle) -> Self {
        app.state::<CodexState>().add_notification_listener();
        Self { app }
    }
}

impl Drop for NotificationListener {
    fn drop(&mut self) {
        let app = self.app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            app.state::<CodexState>().remove_notification_listener();
        });
    }
}

pub async fn rpc_call(
    app: AppHandle,
    method: &str,
    params: Value,
    timeout: Duration,
) -> Result<Value, String> {
    let method = method.to_string();
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<CodexState>();
        state.call(&method, params, timeout)
    })
    .await
    .map_err(|error| format!("codex RPC task failed: {error}"))?
}

pub async fn latest_seq(app: AppHandle) -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<CodexState>();
        state.latest_notification_seq()
    })
    .await
    .map_err(|error| format!("codex notification task failed: {error}"))?
}

pub async fn wait_notification_after(
    app: AppHandle,
    after_seq: u64,
    timeout: Duration,
) -> Result<Option<CodexNotification>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<CodexState>();
        state.wait_notification_after(after_seq, timeout)
    })
    .await
    .map_err(|error| format!("codex notification task failed: {error}"))?
}

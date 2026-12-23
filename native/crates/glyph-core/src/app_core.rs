use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use futures_channel::mpsc::UnboundedReceiver;
use serde::Serialize;
use tokio::runtime::Runtime;

use crate::ai_codex::state::CodexState;
use crate::ai_rig::AiState;
use crate::deeplink::DeeplinkState;
use crate::events::{CoreEvent, EventHub, EventReceiver, EventTarget};
use crate::external_markdown::ExternalMarkdownState;
use crate::git_sync::GitSyncState;
use crate::interface_state::InterfaceStateStore;
use crate::open_edits::{OpenEdits, SaveReply};
use crate::settings::SettingsStore;
use crate::space::SpaceState;
use crate::updater::service::UpdateState;
use crate::updater::UpdateSource;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub identifier: String,
}

#[derive(Clone, Debug)]
pub struct CoreConfig {
    pub info: AppInfo,
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub log_dir: PathBuf,
    pub update_source: Option<UpdateSource>,
}

impl CoreConfig {
    pub fn for_app(info: AppInfo) -> Result<Self, String> {
        let config_dir = dirs::config_dir()
            .ok_or_else(|| "could not resolve the config folder".to_string())?
            .join(&info.identifier);
        let data_dir = dirs::data_dir()
            .ok_or_else(|| "could not resolve the data folder".to_string())?
            .join(&info.identifier);
        let log_dir = default_log_dir(&info.identifier)?;
        Ok(Self {
            info,
            config_dir,
            data_dir,
            log_dir,
            update_source: None,
        })
    }

    pub fn in_dir(info: AppInfo, dir: &Path) -> Self {
        Self {
            info,
            config_dir: dir.to_path_buf(),
            data_dir: dir.to_path_buf(),
            log_dir: dir.join("logs"),
            update_source: None,
        }
    }
}

#[cfg(target_os = "macos")]
fn default_log_dir(identifier: &str) -> Result<PathBuf, String> {
    Ok(dirs::home_dir()
        .ok_or_else(|| "could not resolve the home folder".to_string())?
        .join("Library/Logs")
        .join(identifier))
}

#[cfg(not(target_os = "macos"))]
fn default_log_dir(identifier: &str) -> Result<PathBuf, String> {
    Ok(dirs::data_local_dir()
        .ok_or_else(|| "could not resolve the data folder".to_string())?
        .join(identifier)
        .join("logs"))
}

struct RuntimeHandle(Option<Runtime>);

impl RuntimeHandle {
    fn handle(&self) -> &tokio::runtime::Handle {
        self.0
            .as_ref()
            .expect("the runtime lives as long as the core")
            .handle()
    }
}

impl Drop for RuntimeHandle {
    fn drop(&mut self) {
        if let Some(runtime) = self.0.take() {
            runtime.shutdown_background();
        }
    }
}

struct CoreInner {
    config: CoreConfig,
    runtime: RuntimeHandle,
    events: EventHub,
    space: SpaceState,
    ai: AiState,
    codex: CodexState,
    git_sync: GitSyncState,
    external_markdown: ExternalMarkdownState,
    deeplinks: DeeplinkState,
    settings: SettingsStore,
    interface_state: InterfaceStateStore,
    updates: UpdateState,
    open_edits: OpenEdits,
}

#[derive(Clone)]
pub struct Core(Arc<CoreInner>);

impl Core {
    pub fn new(config: CoreConfig) -> Result<Self, String> {
        std::fs::create_dir_all(&config.config_dir).map_err(|error| error.to_string())?;
        std::fs::create_dir_all(&config.data_dir).map_err(|error| error.to_string())?;
        crate::index::paths::init_index_root(&config.config_dir)?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("glyph-core")
            .enable_all()
            .build()
            .map_err(|error| error.to_string())?;
        let settings = SettingsStore::open(config.data_dir.join("settings.json"));
        let interface_state = InterfaceStateStore::new(&config.config_dir);
        Ok(Self(Arc::new(CoreInner {
            config,
            runtime: RuntimeHandle(Some(runtime)),
            events: EventHub::default(),
            space: SpaceState::default(),
            ai: AiState::default(),
            codex: CodexState::default(),
            git_sync: GitSyncState::default(),
            external_markdown: ExternalMarkdownState::default(),
            deeplinks: DeeplinkState::default(),
            settings,
            interface_state,
            updates: UpdateState::default(),
            open_edits: OpenEdits::default(),
        })))
    }

    pub fn info(&self) -> &AppInfo {
        &self.0.config.info
    }

    pub fn config_dir(&self) -> &Path {
        &self.0.config.config_dir
    }

    pub fn data_dir(&self) -> &Path {
        &self.0.config.data_dir
    }

    pub fn log_dir(&self) -> &Path {
        &self.0.config.log_dir
    }

    pub(crate) fn update_source(&self) -> Option<&UpdateSource> {
        self.0.config.update_source.as_ref()
    }

    pub fn space(&self) -> &SpaceState {
        &self.0.space
    }

    pub fn settings(&self) -> &SettingsStore {
        &self.0.settings
    }

    pub(crate) fn interface_state(&self) -> &InterfaceStateStore {
        &self.0.interface_state
    }

    pub(crate) fn updates(&self) -> &UpdateState {
        &self.0.updates
    }

    pub(crate) fn ai(&self) -> &AiState {
        &self.0.ai
    }

    pub(crate) fn codex(&self) -> &CodexState {
        &self.0.codex
    }

    pub(crate) fn git_sync(&self) -> &GitSyncState {
        &self.0.git_sync
    }

    pub(crate) fn external_markdown(&self) -> &ExternalMarkdownState {
        &self.0.external_markdown
    }

    pub(crate) fn deeplinks(&self) -> &DeeplinkState {
        &self.0.deeplinks
    }

    pub fn save_requests(&self) -> UnboundedReceiver<SaveReply> {
        self.0.open_edits.requests()
    }

    pub(crate) async fn save_open_edits(&self) -> Result<(), String> {
        self.0.open_edits.save().await
    }

    pub fn subscribe(&self) -> EventReceiver {
        self.0.events.subscribe()
    }

    pub fn emit(&self, event: impl Into<CoreEvent>) {
        self.0.events.send(EventTarget::All, event.into());
    }

    pub fn emit_to(&self, window: &str, event: impl Into<CoreEvent>) {
        self.0
            .events
            .send(EventTarget::Window(window.to_string()), event.into());
    }

    pub fn spawn<F>(&self, future: F) -> tokio::task::JoinHandle<F::Output>
    where
        F: Future + Send + 'static,
        F::Output: Send + 'static,
    {
        self.0.runtime.handle().spawn(future)
    }

    pub async fn run<F, T>(&self, future: F) -> Result<T, String>
    where
        F: Future<Output = Result<T, String>> + Send + 'static,
        T: Send + 'static,
    {
        self.spawn(future)
            .await
            .map_err(|error| error.to_string())?
    }

    pub async fn run_blocking<F, T>(&self, work: F) -> Result<T, String>
    where
        F: FnOnce() -> Result<T, String> + Send + 'static,
        T: Send + 'static,
    {
        self.0
            .runtime
            .handle()
            .spawn_blocking(work)
            .await
            .map_err(|error| error.to_string())?
    }
}

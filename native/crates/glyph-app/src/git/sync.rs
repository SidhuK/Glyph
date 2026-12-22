use std::time::Duration;

use glyph_core::{
    CoreEvent,
    api::{GitSyncStatus, git_sync_config_read, git_sync_run, git_sync_status_read},
    git_sync::{
        auto_sync_prompt::auto_sync_prompt,
        schedule::auto_sync_interval,
        types::{GitSyncPhase, GitSyncRunMode, GitSyncRunRequest},
    },
};
use gpui::{App, AppContext as _, Context, SharedString, Subscription, Task, Window};

use crate::{
    app::{Saves, core_events, settings},
    shell::SpaceAccess,
    t,
    ui::Toast,
};

const FAILED: &str = "glyph-git-sync-error";

pub struct GitSync {
    pub(super) access: SpaceAccess,
    saves: Saves,
    status: Option<GitSyncStatus>,
    error: Option<SharedString>,
    has_asked: bool,
    has_run: bool,
    reading: Option<Task<()>>,
    running: Option<Task<()>>,
    schedule: Option<Task<()>>,
    _events: Subscription,
}

pub(super) fn report_failure(error: String, window: &mut Window, cx: &mut App) {
    tracing::error!(%error, "git sync failed");
    Toast::error(t!("gitSync.failed"))
        .description(error)
        .key(FAILED)
        .show(window, cx);
}

impl GitSync {
    pub fn start(
        access: SpaceAccess,
        saves: Saves,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let events = core_events(cx);
        let events = cx.subscribe_in(&events, window, |git, _, envelope, window, cx| {
            if let CoreEvent::GitSyncStatus(status) = &envelope.event
                && envelope.target.reaches(&git.access.window)
            {
                git.follow(status.clone(), window, cx);
            }
        });
        let mut git = Self {
            access,
            saves,
            status: None,
            error: None,
            has_asked: false,
            has_run: false,
            reading: None,
            running: None,
            schedule: None,
            _events: events,
        };
        git.refresh(window, cx);
        git
    }

    pub fn status(&self) -> Option<&GitSyncStatus> {
        self.status.as_ref()
    }

    pub fn error(&self) -> Option<SharedString> {
        self.error.clone()
    }

    pub fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let access = self.access.clone();
        let read =
            cx.background_spawn(async move { git_sync_status_read(&access.core, &access.window) });
        self.reading = Some(cx.spawn_in(window, async move |git, cx| {
            let status = read.await;
            let shown = git.update_in(cx, |git, window, cx| match status {
                Ok(status) => git.follow(status, window, cx),
                Err(error) => {
                    tracing::warn!(%error, "could not read the git status");
                    git.error = Some(error.into());
                    cx.notify();
                }
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the space closed before its git status was read");
            }
        }));
    }

    fn follow(&mut self, status: GitSyncStatus, window: &mut Window, cx: &mut Context<Self>) {
        let was_syncing = self.status.as_ref().is_some_and(|status| status.is_syncing);
        if was_syncing && !status.is_syncing {
            Self::announce(&status, window, cx);
        }
        if let Some(prompt) = auto_sync_prompt(&status)
            && !self.has_asked
        {
            self.has_asked = true;
            self.ask_for_auto_sync(&prompt, window, cx);
        }
        self.schedule =
            auto_sync_interval(&status).map(|interval| self.schedule_runs(interval, window, cx));
        if self.schedule.is_some() && !self.has_run {
            self.has_run = true;
            self.run(GitSyncRunMode::Auto, None, window, cx);
        }
        self.error = None;
        self.status = Some(status);
        cx.notify();
    }

    fn announce(status: &GitSyncStatus, window: &mut Window, cx: &mut App) {
        if status.phase == GitSyncPhase::Success {
            Toast::success(t!("gitSync.completed")).show(window, cx);
        } else if status.phase == GitSyncPhase::Error || status.last_error.is_some() {
            let error = status.last_error.clone().or(status.message.clone());
            report_failure(
                error.unwrap_or_else(|| t!("gitSync.failed").to_string()),
                window,
                cx,
            );
        }
    }

    fn schedule_runs(
        &self,
        interval: Duration,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        cx.spawn_in(window, async move |git, cx| {
            loop {
                cx.background_executor().timer(interval).await;
                let started = git.update_in(cx, |git, window, cx| {
                    git.run(GitSyncRunMode::Auto, None, window, cx);
                });
                if started.is_err() {
                    break;
                }
            }
        })
    }

    pub fn sync_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let access = self.access.clone();
        let config =
            cx.background_spawn(async move { git_sync_config_read(&access.core, &access.window) });
        self.reading = Some(cx.spawn_in(window, async move |git, cx| {
            let config = config.await;
            let started = git.update_in(cx, |git, window, cx| match config {
                Ok(Some(config)) if config.prompt_for_commit_message => {
                    git.ask_for_commit_message(window, cx);
                }
                Ok(_) => git.run(GitSyncRunMode::Manual, None, window, cx),
                Err(error) => report_failure(error, window, cx),
            });
            if let Err(error) = started {
                tracing::debug!(%error, "the space closed before it was synced");
            }
        }));
    }

    pub(super) fn commit_and_sync(
        &mut self,
        message: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.run(GitSyncRunMode::Manual, Some(message), window, cx);
    }

    fn run(
        &mut self,
        mode: GitSyncRunMode,
        message: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if mode == GitSyncRunMode::Auto && self.running.is_some() {
            return;
        }
        let saved = self.saves.flush(cx);
        let request = GitSyncRunRequest::new(mode, settings(cx), message);
        let access = self.access.clone();
        self.running = Some(cx.spawn_in(window, async move |git, cx| {
            let result = match saved.await {
                Ok(()) => {
                    cx.background_spawn(async move {
                        git_sync_run(&access.core, &access.window, request)
                    })
                    .await
                }
                Err(error) => Err(error),
            };
            let shown = git.update_in(cx, |git, window, cx| {
                git.running = None;
                match (result, mode) {
                    (Ok(_), _) => {}
                    (Err(error), GitSyncRunMode::Manual) => report_failure(error, window, cx),
                    (Err(error), GitSyncRunMode::Auto) => {
                        tracing::warn!(%error, "an automatic git sync did not start");
                    }
                }
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the space closed while a sync was starting");
            }
        }));
    }
}

#[cfg(test)]
mod tests;

use std::{collections::HashSet, sync::Arc};

use glyph_core::{
    api::{
        ReadyUpdate, UPDATE_CHECK_INTERVAL, update_download_ready, update_install, update_ready,
    },
    settings::options::ReleaseChannel,
};
use gpui::{App, AppContext as _, Global, SharedString, Task, Window};

use crate::{
    app::{core, save_then, settings},
    licensing::License,
    platform::allow_quitting,
    shell::ShellSettings,
    t,
    ui::report_error,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckOutcome {
    UpToDate,
    Ready(SharedString),
    Failed(SharedString),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Check {
    Asked,
    Scheduled,
}

#[derive(Default)]
pub struct Updater {
    is_allowed: bool,
    channel: Option<ReleaseChannel>,
    ready: Option<Arc<ReadyUpdate>>,
    outcome: Option<CheckOutcome>,
    checking: usize,
    launched: HashSet<ReleaseChannel>,
    schedule: Option<Task<()>>,
}

impl Global for Updater {}

pub fn init(cx: &mut App) {
    cx.set_global(Updater {
        is_allowed: !cfg!(debug_assertions),
        ..Updater::default()
    });
    cx.observe_global::<License>(Updater::follow).detach();
    cx.observe_global::<ShellSettings>(Updater::follow).detach();
}

impl Updater {
    pub fn is_checking(cx: &App) -> bool {
        cx.global::<Self>().checking > 0
    }

    pub fn ready_version(cx: &App) -> Option<SharedString> {
        let ready = cx.global::<Self>().ready.as_ref()?;
        Some(ready.update.version.clone().into())
    }

    pub fn outcome(cx: &App) -> Option<CheckOutcome> {
        cx.global::<Self>().outcome.clone()
    }

    pub fn forget_outcome(cx: &mut App) {
        cx.global_mut::<Self>().outcome = None;
    }

    fn follow(cx: &mut App) {
        let can_update = License::status(cx).is_some_and(|status| status.can_auto_update);
        let is_allowed = cx.global::<Self>().is_allowed && can_update;
        let channel = is_allowed.then(|| settings(cx).ui.release_channel);
        if cx.global::<Self>().channel == channel {
            return;
        }
        let ready = channel.and_then(|_| update_ready(core(cx)));
        let schedule = channel.map(|_| Self::schedule(cx));
        let updater = cx.global_mut::<Self>();
        updater.channel = channel;
        updater.ready = ready;
        updater.outcome = None;
        updater.schedule = schedule;
        if channel.is_some_and(|channel| updater.launched.insert(channel)) {
            Self::run(Check::Scheduled, cx);
        }
        cx.refresh_windows();
    }

    fn schedule(cx: &App) -> Task<()> {
        cx.spawn(async move |cx| {
            loop {
                cx.background_executor().timer(UPDATE_CHECK_INTERVAL).await;
                cx.update(|cx| Self::run(Check::Scheduled, cx));
            }
        })
    }

    pub fn check(cx: &mut App) {
        Self::forget_outcome(cx);
        Self::run(Check::Asked, cx);
    }

    fn run(kind: Check, cx: &mut App) {
        let updater = cx.global_mut::<Self>();
        let Some(channel) = updater.channel else {
            if kind == Check::Asked {
                updater.outcome = Some(CheckOutcome::UpToDate);
                cx.refresh_windows();
            }
            return;
        };
        updater.checking += 1;
        let core = core(cx).clone();
        let found = cx.background_spawn(async move { update_download_ready(&core).await });
        cx.spawn(async move |cx| {
            let found = found.await;
            cx.update(|cx| Self::checked(kind, channel, found, cx));
        })
        .detach();
        cx.refresh_windows();
    }

    fn checked(
        kind: Check,
        channel: ReleaseChannel,
        found: Result<Option<Arc<ReadyUpdate>>, String>,
        cx: &mut App,
    ) {
        let updater = cx.global_mut::<Self>();
        updater.checking -= 1;
        if let Err(error) = &found {
            tracing::warn!(%error, "the update check failed");
        }
        if updater.channel == Some(channel) {
            let outcome = match found {
                Ok(Some(update)) => {
                    let version = update.update.version.clone().into();
                    updater.ready = Some(update);
                    CheckOutcome::Ready(version)
                }
                Ok(None) => CheckOutcome::UpToDate,
                Err(error) => CheckOutcome::Failed(error.into()),
            };
            if kind == Check::Asked {
                updater.outcome = Some(outcome);
            }
        }
        cx.refresh_windows();
    }

    pub fn install(window: &mut Window, cx: &mut App) {
        let Some(update) = cx.global::<Self>().ready.clone() else {
            return;
        };
        let handle = window.window_handle();
        save_then(t!("updates.installFailed"), cx, move |cx| {
            let installed = cx.background_spawn(async move { update_install(&update) });
            cx.spawn(async move |cx| {
                let installed = installed.await;
                cx.update(|cx| match installed {
                    Ok(app) => {
                        cx.set_restart_path(app);
                        allow_quitting();
                        cx.restart();
                    }
                    Err(error) => {
                        let shown = handle.update(cx, |_, window, cx| {
                            report_error(t!("updates.installFailed"), &error, window, cx);
                        });
                        if let Err(closed) = shown {
                            tracing::error!(%closed, %error, "the update was not installed");
                        }
                    }
                });
            })
            .detach();
        });
    }
}

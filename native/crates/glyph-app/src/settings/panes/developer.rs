use std::path::PathBuf;

use glyph_core::{
    api::{diagnostics_clear_logs, diagnostics_default_file_name, diagnostics_export_logs},
    settings::app_settings::DIAGNOSTIC_LOGGING,
};
use gpui::{AppContext as _, Context, IntoElement, Render, Task, Window};

use crate::{
    app::core,
    settings::{
        pane::Pane,
        parts::{Section, SettingsButton, Tone},
    },
    t,
    ui::Toast,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum LogTask {
    Export,
    Clear,
}

pub(super) struct Developer {
    pane: Pane,
    running: Option<(LogTask, Task<()>)>,
}

impl Developer {
    pub fn new(pane: Pane) -> Self {
        Self {
            pane,
            running: None,
        }
    }

    fn is_running(&self, wanted: LogTask) -> bool {
        matches!(&self.running, Some((task, _)) if *task == wanted)
    }

    fn finish(&mut self, result: Result<(), String>, cx: &mut Context<Self>) -> bool {
        self.running = None;
        cx.notify();
        let Err(error) = result else {
            return true;
        };
        self.pane.rows.update(cx, |rows, cx| rows.fail(error, cx));
        false
    }

    fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pane.rows.update(cx, |rows, cx| rows.clear_error(cx));
        let core = core(cx).clone();
        let home = std::env::home_dir().unwrap_or_else(|| PathBuf::from("/"));
        let folder = home.join("Desktop");
        let name = diagnostics_default_file_name();
        let chosen = cx.prompt_for_new_path(&folder, Some(&name));
        let task = cx.spawn_in(window, async move |developer, cx| {
            let result = match chosen.await {
                Ok(Ok(Some(path))) => {
                    cx.background_spawn(async move { diagnostics_export_logs(&core, &path) })
                        .await
                }
                Ok(Err(error)) => Err(error.to_string()),
                Ok(Ok(None)) | Err(_) => Ok(()),
            };
            let shown = developer.update(cx, |developer, cx| developer.finish(result, cx));
            if let Err(error) = shown {
                tracing::debug!(%error, "settings closed during a log export");
            }
        });
        self.running = Some((LogTask::Export, task));
        cx.notify();
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pane.rows.update(cx, |rows, cx| rows.clear_error(cx));
        let cleared = cx.background_spawn(async move { diagnostics_clear_logs() });
        let task = cx.spawn_in(window, async move |developer, cx| {
            let result = cleared.await;
            let shown = developer.update_in(cx, |developer, window, cx| {
                if developer.finish(result, cx) {
                    Toast::success(t!("settings.general:developer.diagnostics.clear.done"))
                        .show(window, cx);
                }
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "settings closed while logs were cleared");
            }
        });
        self.running = Some((LogTask::Clear, task));
        cx.notify();
    }
}

impl Render for Developer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_exporting = self.is_running(LogTask::Export);
        let action = if is_exporting {
            t!("settings.general:developer.diagnostics.export.exporting")
        } else {
            t!("settings.general:developer.diagnostics.export.action")
        };
        let developer = cx.entity();
        let export = SettingsButton::new("export-logs", action, move |window, cx| {
            developer.update(cx, |developer, cx| developer.export(window, cx));
        });
        let developer = cx.entity();
        let clear = SettingsButton::new(
            "clear-logs",
            t!("settings.general:developer.diagnostics.clear.action"),
            move |window, cx| developer.update(cx, |developer, cx| developer.clear(window, cx)),
        );
        let is_logging = self.pane.settings(cx).ui.diagnostic_logging;
        let section = Section::new(t!("settings.general:developer.diagnostics.title"))
            .description(t!("settings.general:developer.diagnostics.description"))
            .row(
                self.pane
                    .app_toggle(
                        "developer-diagnostic-logging",
                        t!("settings.general:developer.diagnostics.logging.label"),
                        is_logging,
                        &DIAGNOSTIC_LOGGING,
                        cx,
                    )
                    .help(t!(
                        "settings.general:developer.diagnostics.logging.description"
                    )),
            )
            .row(
                self.pane
                    .row(
                        "developer-export-logs",
                        t!("settings.general:developer.diagnostics.export.label"),
                        cx,
                    )
                    .help(t!(
                        "settings.general:developer.diagnostics.export.description"
                    ))
                    .control(export.disabled(is_exporting)),
            )
            .row(
                self.pane
                    .row(
                        "developer-clear-logs",
                        t!("settings.general:developer.diagnostics.clear.label"),
                        cx,
                    )
                    .help(t!(
                        "settings.general:developer.diagnostics.clear.description"
                    ))
                    .control(
                        clear
                            .tone(Tone::Destructive)
                            .disabled(self.is_running(LogTask::Clear)),
                    ),
            );
        super::frame(&self.pane, vec![section.into_any_element()], cx)
    }
}

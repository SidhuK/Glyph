use std::time::Duration;

use glyph_core::{
    api::{Period, period_note_ensure_with_settings},
    dates::periods::PeriodKind,
};
use gpui::{App, Window};

use crate::{
    commands::{Command, RunCommand},
    shell::ShellContext,
    t,
    ui::Toast,
};

const SETUP_TOAST: Duration = Duration::from_millis(7200);

pub fn show_period_setup(window: &mut Window, cx: &mut App) {
    Toast::info(t!("periodSetup.title"))
        .description(t!("periodSetup.description"))
        .action(t!("periodSetup.openSettings"), |window, cx| {
            window.dispatch_action(Box::new(RunCommand(Command::OpenSpaceSettings)), cx);
        })
        .duration(SETUP_TOAST)
        .key("daily-notes-setup")
        .show(window, cx);
}

impl ShellContext {
    pub fn open_current_period(&self, kind: PeriodKind, window: &mut Window, cx: &mut App) {
        let today = chrono::Local::now().date_naive();
        self.open_period(Period::containing(kind, today), window, cx);
    }

    pub fn open_period(&self, period: Period, window: &mut Window, cx: &mut App) {
        let settings = self.settings(cx).clone();
        if !settings.daily_notes.is_enabled(period.kind()) {
            return;
        }
        if settings.daily_notes.folder.is_none() {
            return show_period_setup(window, cx);
        }
        self.act(
            window,
            cx,
            move |core, window| period_note_ensure_with_settings(core, window, &settings, period),
            |context, path, _, cx| {
                if let Some(path) = path {
                    context.open_file(path, cx);
                }
            },
        );
    }
}

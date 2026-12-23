mod dialog;
mod nav;
mod pane;
mod panes;
mod parts;
mod picking;
mod search;
#[cfg(test)]
mod tests;
mod view;
mod writes;

use std::collections::HashMap;

use glyph_core::settings::SettingsTab;
use gpui::{App, AppContext as _, Entity, Focusable as _, Global, WeakEntity, Window, WindowId};

pub use dialog::SettingsDialog;
pub use writes::setting_error_text;

use crate::{
    commands::{Command, register},
    palette::palette_in,
    ui::open_sheet,
};

#[derive(Default)]
struct OpenSettings {
    dialogs: HashMap<WindowId, WeakEntity<SettingsDialog>>,
    tabs: HashMap<WindowId, SettingsTab>,
}

impl Global for OpenSettings {}

const COMMANDS: [(Command, Option<SettingsTab>); 7] = [
    (Command::OpenSettings, None),
    (Command::OpenAbout, Some(SettingsTab::About)),
    (Command::OpenAiSettings, Some(SettingsTab::Ai)),
    (Command::OpenGitSyncSettings, Some(SettingsTab::Git)),
    (Command::OpenLicenseSettings, Some(SettingsTab::General)),
    (Command::OpenShortcutsSettings, Some(SettingsTab::Shortcuts)),
    (Command::OpenSpaceSettings, Some(SettingsTab::Space)),
];

pub fn init(cx: &mut App) {
    writes::init(cx);
    cx.set_global(OpenSettings::default());
    cx.on_window_closed(|cx, id| {
        let open = cx.global_mut::<OpenSettings>();
        open.dialogs.remove(&id);
        open.tabs.remove(&id);
    })
    .detach();
    for (command, tab) in COMMANDS {
        register(command, cx, move |window, cx| {
            open_settings(tab, window, cx);
        });
    }
}

pub fn settings_in(window: &Window, cx: &App) -> Option<Entity<SettingsDialog>> {
    let id = window.window_handle().window_id();
    let dialog = cx.global::<OpenSettings>().dialogs.get(&id)?.upgrade()?;
    dialog.read(cx).is_open().then_some(dialog)
}

pub fn open_settings(tab: Option<SettingsTab>, window: &mut Window, cx: &mut App) {
    if let Some(open) = settings_in(window, cx) {
        if let Some(tab) = tab {
            open.update(cx, |dialog, cx| dialog.show(tab, cx));
        }
        return;
    }
    if let Some(palette) = palette_in(window, cx) {
        palette.update(cx, |palette, cx| palette.close(window, cx));
    }
    let id = window.window_handle().window_id();
    let last = cx.global::<OpenSettings>().tabs.get(&id).copied();
    let tab = tab.or(last).unwrap_or_default();
    let settings = cx.new(|cx| SettingsDialog::new(tab, window, cx));
    let open = cx.global_mut::<OpenSettings>();
    open.dialogs.insert(id, settings.downgrade());
    let closing = settings.downgrade();
    let dialog = open_sheet(
        &settings,
        window,
        cx,
        |window, _| view::frame(window),
        move |window, cx| {
            if let Some(settings) = closing.upgrade() {
                settings.update(cx, |settings, cx| settings.closed(window, cx));
            }
        },
    );
    settings.update(cx, |settings, cx| settings.opened(dialog, cx));
    let focus = settings.focus_handle(cx);
    window.focus(&focus, cx);
}

fn remember_tab(tab: SettingsTab, window: &Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    cx.global_mut::<OpenSettings>().tabs.insert(id, tab);
}

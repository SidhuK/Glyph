use glyph_core::{
    api::{AppSettings, registered_spaces_list, settings_load_for_window},
    windows::MAIN_WINDOW_LABEL,
};
use gpui::{App, AppContext as _, Global, Task};

use super::{Preferences, app_icon, change_language, core};
use crate::{
    commands::{self, RecentSpace, update_menu_state},
    shell::ShellSettings,
    theme::Theme,
    windows::follow_shortcuts,
};

const SHOWN_SPACES: usize = 20;

struct LoadedSettings {
    current: AppSettings,
    reload: Option<Task<()>>,
    spaces: Option<Task<()>>,
}

impl Global for LoadedSettings {}

pub(super) fn init(settings: AppSettings, cx: &mut App) {
    show_menu_choices(&settings, cx);
    cx.set_global(LoadedSettings {
        current: settings,
        reload: None,
        spaces: None,
    });
    reload_registered_spaces(cx);
}

pub fn settings(cx: &App) -> &AppSettings {
    &cx.global::<LoadedSettings>().current
}

pub(super) fn reload(cx: &mut App) {
    let core = core(cx).clone();
    let loaded =
        cx.background_spawn(async move { settings_load_for_window(&core, MAIN_WINDOW_LABEL) });
    let task = cx.spawn(async move |cx| {
        let settings = loaded.await;
        cx.update(|cx| apply_settings(settings, cx));
    });
    cx.global_mut::<LoadedSettings>().reload = Some(task);
}

pub(super) fn reload_registered_spaces(cx: &mut App) {
    let core = core(cx).clone();
    let loaded = cx.background_spawn(async move { registered_spaces_list(&core) });
    let task = cx.spawn(async move |cx| {
        let spaces = loaded.await;
        cx.update(|cx| {
            cx.global_mut::<LoadedSettings>().current.recent_spaces = spaces;
            show_recent_spaces(cx);
        });
    });
    cx.global_mut::<LoadedSettings>().spaces = Some(task);
}

pub(crate) fn show_recent_spaces(cx: &mut App) {
    let open = crate::shell::open_space_paths(cx);
    let spaces = settings(cx).recent_spaces.iter();
    let spaces: Vec<RecentSpace> = spaces
        .filter(|path| !open.iter().any(|open| open.as_ref() == path.as_str()))
        .take(SHOWN_SPACES)
        .map(|path| RecentSpace {
            path: path.clone().into(),
        })
        .collect();
    update_menu_state(cx, |state| state.recent_spaces = spaces);
}

fn show_menu_choices(settings: &AppSettings, cx: &mut App) {
    let notes = settings.daily_notes.clone();
    update_menu_state(cx, |state| {
        state.weekly_notes = notes.weekly_notes;
        state.monthly_notes = notes.monthly_notes;
        state.quarterly_notes = notes.quarterly_notes;
    });
}

pub fn apply_settings(settings: AppSettings, cx: &mut App) {
    let layout = ShellSettings::get(cx).layout;
    let next = Preferences::with_layout(settings, layout);
    let previous = Preferences::with_layout(self::settings(cx).clone(), layout);
    if next.settings == previous.settings {
        return;
    }
    show_menu_choices(&next.settings, cx);
    let icon = next.settings.ui.app_icon;
    cx.global_mut::<LoadedSettings>().current = next.settings;
    if icon != previous.settings.ui.app_icon {
        app_icon::show(icon);
    }
    if next.appearance != previous.appearance {
        Theme::update_settings(cx, |appearance| *appearance = next.appearance);
    }
    if next.language != previous.language {
        change_language(next.language, cx);
    }
    if next.shortcuts != previous.shortcuts {
        commands::set_shortcuts(next.shortcuts, cx);
        follow_shortcuts(cx);
    }
    ShellSettings::update(cx, |shell| *shell = next.shell);
}

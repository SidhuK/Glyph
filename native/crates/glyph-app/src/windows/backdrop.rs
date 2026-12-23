use gpui::{App, Window};

use super::open::{WindowRole, role_of};
use crate::{
    platform::{Backdrop, show_backdrop},
    theme::{ActiveTheme as _, Theme, ThemeMode},
};

pub fn window_backdrop(cx: &App) -> Backdrop {
    let theme = cx.theme();
    match (theme.settings.translucent, theme.is_dark()) {
        (false, _) => Backdrop::Opaque,
        (true, false) => Backdrop::LightWindow,
        (true, true) => Backdrop::DarkWindow,
    }
}

fn wanted(window: &Window, cx: &App) -> (Backdrop, Option<bool>) {
    let floats = matches!(
        role_of(window.window_handle().window_id(), cx),
        Some(WindowRole::QuickNote | WindowRole::QuickSearch)
    );
    let backdrop = if floats {
        Backdrop::FloatingCard
    } else {
        window_backdrop(cx)
    };
    let settings = &cx.theme().settings;
    let forced = match settings.mode {
        _ if !settings.translucent => None,
        ThemeMode::System => None,
        ThemeMode::Light => Some(false),
        ThemeMode::Dark => Some(true),
    };
    (backdrop, forced)
}

pub fn follow_backdrop(window: &mut Window, cx: &mut App) {
    let shown = std::cell::Cell::new(None);
    let update = move |window: &mut Window, cx: &mut App| {
        let next = wanted(window, cx);
        if shown.replace(Some(next)) == Some(next) {
            return;
        }
        if let Err(error) = show_backdrop(window, next.0, next.1) {
            tracing::error!(%error, "the window background could not change");
        }
    };
    update(window, cx);
    Theme::observe_in(window, cx, update).detach();
    window
        .observe_window_appearance(|_, cx| {
            let system = cx.window_appearance().into();
            Theme::set_system_appearance(system, cx);
        })
        .detach();
}

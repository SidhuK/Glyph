use gpui::{App, Window};

use super::{
    WindowRole, hide,
    open::{is_hidden, role_of},
};
use crate::app::{Leaving, keep_geometry, quit, saves_in};

pub fn close_window(window: &mut Window, cx: &mut App) {
    let handle = window.window_handle();
    match role_of(handle.window_id(), cx) {
        Some(WindowRole::QuickNote | WindowRole::QuickSearch) => hide(window, cx),
        Some(WindowRole::Main) => {
            keep_geometry(cx);
            save_and(window, cx, hide);
        }
        Some(WindowRole::Note(_)) | None => {
            save_and(window, cx, |window, _| window.remove_window());
        }
    }
}

fn save_and(window: &mut Window, cx: &mut App, act: impl FnOnce(&mut Window, &mut App) + 'static) {
    Leaving::all(saves_in(window, cx)).then(window, cx, act);
}

pub(super) fn quit_without_windows(cx: &mut App) {
    if cfg!(any(target_os = "macos", test)) {
        return;
    }
    let shown = cx.windows();
    let mut shown = shown
        .iter()
        .filter(|window| !is_hidden(window.window_id(), cx));
    if shown.next().is_none() {
        cx.defer(quit);
    }
}

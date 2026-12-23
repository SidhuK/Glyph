use gpui::{App, Window};

use super::{
    WindowRole, hide,
    open::{close_refusal, is_hidden, role_of},
};
use crate::{
    app::{keep_geometry, quit, save_window, show_save_failure},
    t,
};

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
    let handle = window.window_handle();
    let saved = save_window(window, cx);
    cx.spawn(async move |cx| {
        let saved = saved.await;
        cx.update(|cx| match saved {
            Ok(()) => {
                if let Err(error) = handle.update(cx, |_, window, cx| act(window, cx)) {
                    tracing::warn!(%error, "the window was already closed");
                }
            }
            Err(error) => match close_refusal(handle.window_id(), cx) {
                Some(refused) => {
                    let asked = handle.update(cx, |_, window, cx| refused(error, window, cx));
                    if let Err(error) = asked {
                        tracing::warn!(%error, "the window was already closed");
                    }
                }
                None => show_save_failure(handle, t!("app.closeFailed"), &error, cx),
            },
        });
    })
    .detach();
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

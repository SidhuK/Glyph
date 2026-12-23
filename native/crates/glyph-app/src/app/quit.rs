use glyph_core::own_process::stop_all;
use gpui::{App, Global, Task};

use super::{
    keep_geometry,
    leaving::{may_leave_all, save_everything},
};
use crate::{
    commands::{CloseWindow, Quit},
    platform::finish_quitting,
    windows::close_window,
};

#[derive(Default)]
struct Quitting(Option<Task<()>>);

impl Global for Quitting {}

pub(super) fn init(cx: &mut App) {
    cx.set_global(Quitting::default());
    cx.on_action(|_: &Quit, cx| quit(cx));
    cx.on_action(|_: &CloseWindow, cx| {
        cx.defer(|cx| {
            let Some(window) = cx.active_window() else {
                return;
            };
            if let Err(error) = window.update(cx, |_, window, cx| close_window(window, cx)) {
                tracing::warn!(%error, "the active window closed");
            }
        });
    });
    cx.on_app_quit(|cx| {
        keep_geometry(cx);
        stop_all();
        async {}
    })
    .detach();
}

pub fn quit(cx: &mut App) {
    keep_geometry(cx);
    save_or(
        cx,
        |cx| finish_quitting(true, cx),
        |cx| finish_quitting(false, cx),
    );
}

pub fn save_then(cx: &mut App, act: impl FnOnce(&mut App) + 'static) {
    save_or(cx, act, |_| {});
}

fn save_or(
    cx: &mut App,
    act: impl FnOnce(&mut App) + 'static,
    refuse: impl FnOnce(&mut App) + 'static,
) {
    if cx.global::<Quitting>().0.is_some() {
        return refuse(cx);
    }
    let saved = save_everything(cx);
    let task = cx.spawn(async move |cx| {
        let refused = saved.await;
        let is_allowed = refused.is_empty() || {
            cx.update(refuse);
            may_leave_all(refused, cx).await
        };
        cx.update(|cx| {
            cx.global_mut::<Quitting>().0 = None;
            if is_allowed {
                act(cx);
            }
        });
    });
    cx.global_mut::<Quitting>().0 = Some(task);
}

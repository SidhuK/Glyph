use gpui::{AnyWindowHandle, App, Global, SharedString, Task, Window};

use super::{keep_geometry, saves::flush_window};
use crate::{
    commands::{CloseWindow, Quit},
    platform::finish_quitting,
    ui::Toast,
    windows::{close_window, reveal},
};

pub const SAVE_FAILED: &str = "The open tabs could not be saved. Please try again.";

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
        let saves: Vec<_> = cx
            .windows()
            .into_iter()
            .map(|window| flush_window(window.window_id(), cx))
            .collect();
        async move {
            for save in saves {
                if let Err(error) = save.await {
                    tracing::error!(%error, "changes were not saved before quitting");
                }
            }
        }
    })
    .detach();
}

pub fn show_save_failure(window: AnyWindowHandle, title: SharedString, error: &str, cx: &mut App) {
    tracing::error!(%error, %title, "open notes could not be saved");
    let shown = window.update(cx, |_, window, cx| {
        reveal(window, cx);
        Toast::error(title)
            .key("glyph-save-before-close")
            .description(SAVE_FAILED)
            .show(window, cx);
    });
    if let Err(error) = shown {
        tracing::error!(%error, "could not show the save error");
    }
}

pub fn quit(cx: &mut App) {
    keep_geometry(cx);
    let title = "Could not quit Glyph".into();
    save_or(
        title,
        cx,
        |cx| finish_quitting(true, cx),
        |cx| finish_quitting(false, cx),
    );
}

pub fn save_then(title: SharedString, cx: &mut App, act: impl FnOnce(&mut App) + 'static) {
    save_or(title, cx, act, |_| {});
}

fn save_or(
    title: SharedString,
    cx: &mut App,
    act: impl FnOnce(&mut App) + 'static,
    refuse: impl FnOnce(&mut App) + 'static,
) {
    if cx.global::<Quitting>().0.is_some() {
        return refuse(cx);
    }
    let saves: Vec<_> = cx
        .windows()
        .into_iter()
        .map(|window| (window, flush_window(window.window_id(), cx)))
        .collect();
    let task = cx.spawn(async move |cx| {
        let mut failure = None;
        for (window, save) in saves {
            if let Err(error) = save.await {
                failure = Some((window, error));
            }
        }
        cx.update(|cx| {
            cx.global_mut::<Quitting>().0 = None;
            match failure {
                Some((window, error)) => {
                    show_save_failure(window, title, &error, cx);
                    refuse(cx);
                }
                None => act(cx),
            }
        });
    });
    cx.global_mut::<Quitting>().0 = Some(task);
}

pub fn save_window(window: &Window, cx: &mut App) -> Task<Result<(), String>> {
    flush_window(window.window_handle().window_id(), cx)
}

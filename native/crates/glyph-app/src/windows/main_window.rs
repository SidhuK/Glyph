use gpui::{AnyWindowHandle, App, SharedString, Window};

use super::{
    WindowRole,
    open::{reveal, reveal_later, window_with},
};
use crate::{palette::search_for, shell};

pub fn main_window(cx: &App) -> Option<AnyWindowHandle> {
    window_with(&WindowRole::Main, cx)
}

pub fn show_main_window(cx: &mut App) {
    match main_window(cx) {
        Some(window) => reveal_later(window, cx),
        None => drop(shell::open_main_window(None, cx)),
    }
}

pub fn in_main_window(cx: &mut App, act: impl FnOnce(&mut Window, &mut App) + 'static) {
    let opening = shell::open_main_window(None, cx);
    cx.spawn(async move |cx| {
        let Some(window) = opening.await else {
            return;
        };
        let settled = window.update(cx, |_, window, cx| {
            reveal(window, cx);
            let shell = shell::shell_in(window, cx)?;
            Some(shell.update(cx, |shell, _| shell.settled()))
        });
        let Ok(Some(settled)) = settled else {
            tracing::warn!("the main window closed before it was used");
            return;
        };
        if settled.await.is_err() {
            tracing::warn!("the main window closed while it opened a space");
            return;
        }
        if let Err(error) = window.update(cx, |_, window, cx| act(window, cx)) {
            tracing::warn!(%error, "the main window closed before it was used");
        }
    })
    .detach();
}

pub fn search_in_main(query: SharedString, cx: &mut App) {
    in_main_window(cx, move |window, cx| {
        if let Some(context) = shell::context_in(window, cx) {
            search_for(&context, &query, window, cx);
        }
    });
}

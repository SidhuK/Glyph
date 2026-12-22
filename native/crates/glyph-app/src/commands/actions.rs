use gpui::{Action, App, SharedString, Window, actions};

use super::{
    dispatch::{DispatchError, dispatch},
    manifest::Command,
};

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = glyph, no_json)]
pub struct RunCommand(pub Command);

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = glyph, no_json)]
pub struct OpenSpaceAt(pub SharedString);

actions!(glyph, [Quit, Hide, HideOthers, Minimize, Zoom, CloseWindow]);

pub(super) fn init(cx: &mut App) {
    cx.on_action(|action: &RunCommand, cx| {
        if let Err(error) = dispatch(action.0, cx) {
            report(&error);
        }
    });
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &Minimize, cx| with_active_window(cx, |window| window.minimize_window()));
    cx.on_action(|_: &Zoom, cx| with_active_window(cx, |window| window.zoom_window()));
    cx.on_action(|_: &CloseWindow, cx| with_active_window(cx, |window| window.remove_window()));
}

fn report(error: &DispatchError) {
    tracing::error!(%error, "command failed");
}

fn with_active_window(cx: &mut App, act: impl FnOnce(&mut Window) + 'static) {
    cx.defer(|cx| {
        let Some(window) = cx.active_window() else {
            return;
        };
        if let Err(error) = window.update(cx, |_, window, _| act(window)) {
            tracing::warn!(%error, "the active window closed");
        }
    });
}

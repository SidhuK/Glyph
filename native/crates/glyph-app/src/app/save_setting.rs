use glyph_core::settings::{Setting, setting_write};
use gpui::{App, AppContext as _, SharedString, Window};
use serde::Serialize;

use super::core;
use crate::ui::report_error;

pub fn save_setting<T: Serialize + Send + Sync + 'static>(
    setting: &'static Setting<T>,
    value: T,
    failed: SharedString,
    window: &mut Window,
    cx: &mut App,
) {
    let core = core(cx).clone();
    let saved = cx.background_spawn(async move { setting_write(&core, setting, &value) });
    window
        .spawn(cx, async move |cx| {
            let Err(error) = saved.await else {
                return;
            };
            let shown = cx.update(|window, cx| report_error(failed, &error, window, cx));
            if let Err(error) = shown {
                tracing::debug!(%error, "the window closed before a setting was saved");
            }
        })
        .detach();
}

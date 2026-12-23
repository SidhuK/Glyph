use glyph_core::{
    Core,
    settings::editable::{SettingEditError, editable_setting_write},
};
use gpui::{App, AppContext as _, Entity, Global, SharedString, Task};
use serde_json::Value;

use super::pane::Rows;
use crate::{app::core, t};

type Work = Box<dyn FnOnce(&Core, &str) -> Result<(), String> + Send>;

pub(super) struct SettingWrite {
    window: SharedString,
    work: Work,
}

#[derive(Default)]
struct WriteQueue(Option<Task<()>>);

impl Global for WriteQueue {}

pub(super) fn init(cx: &mut App) {
    cx.set_global(WriteQueue::default());
}

pub fn setting_error_text(error: SettingEditError) -> String {
    match error {
        SettingEditError::InvalidValue => t!("commandPalette.invalidSettingValue").to_string(),
        SettingEditError::SpaceRequired => t!("commandPalette.spaceRequired").to_string(),
        SettingEditError::Failed(error) => error,
    }
}

impl SettingWrite {
    pub fn new(
        window: SharedString,
        work: impl FnOnce(&Core, &str) -> Result<(), String> + Send + 'static,
    ) -> Self {
        Self {
            window,
            work: Box::new(work),
        }
    }

    pub fn editable(window: SharedString, id: &'static str, value: Value) -> Self {
        Self::new(window, move |core, window| {
            editable_setting_write(core, window, id, &value).map_err(setting_error_text)
        })
    }
}

pub(super) fn queue_write(rows: &Entity<Rows>, write: SettingWrite, cx: &mut App) {
    rows.update(cx, |rows, cx| {
        rows.saving += 1;
        rows.clear_error(cx);
    });
    let core = core(cx).clone();
    let rows = rows.downgrade();
    let previous = cx.global_mut::<WriteQueue>().0.take();
    let task = cx.spawn(async move |cx| {
        if let Some(previous) = previous {
            previous.await;
        }
        let SettingWrite { window, work } = write;
        let written = cx
            .background_spawn(async move { work(&core, &window) })
            .await;
        let error = written
            .inspect_err(|error| tracing::error!(%error, "could not save a setting"))
            .err();
        let shown = rows.update(cx, |rows, cx| {
            rows.saving -= 1;
            if let Some(error) = error {
                rows.fail(error, cx);
            }
            cx.notify();
        });
        if let Err(closed) = shown {
            tracing::debug!(%closed, "settings closed before a setting was saved");
        }
    });
    cx.global_mut::<WriteQueue>().0 = Some(task);
}

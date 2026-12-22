use std::time::Duration;

use glyph_core::{
    api::{PanelWidths, setting_write},
    settings::app_settings::FOLIO_NOTES_WIDTH,
};
use gpui::{App, AppContext as _, Global, Task};

use super::{LayoutSettings, ShellSettings};
use crate::app::{core, update_interface_state};

const SAVE_DELAY: Duration = Duration::from_millis(250);

#[derive(Default)]
struct PendingLayout(Option<Task<()>>);

impl Global for PendingLayout {}

pub(super) fn save_layout(sizes: LayoutSettings, cx: &mut App) {
    let list_changed = ShellSettings::get(cx).layout.list_width != sizes.list_width;
    cx.global_mut::<ShellSettings>().layout = sizes;
    let list_changed = list_changed || cx.default_global::<PendingLayout>().0.is_some();
    let task = cx.spawn(async move |cx| {
        cx.background_executor().timer(SAVE_DELAY).await;
        cx.update(|cx| {
            cx.default_global::<PendingLayout>().0 = None;
            write(sizes, list_changed, cx);
        });
    });
    cx.default_global::<PendingLayout>().0 = Some(task);
}

fn write(sizes: LayoutSettings, list_changed: bool, cx: &App) {
    let widths = PanelWidths {
        sidebar: sizes.sidebar_width.as_f32().round().into(),
        right_panel: sizes.panel_width.as_f32().round().into(),
    };
    update_interface_state(cx, move |state| state.panel_widths = Some(widths));
    if !list_changed {
        return;
    }
    let core = core(cx).clone();
    let list_width = sizes.list_width.as_f32().round() as u32;
    cx.background_spawn(async move {
        if let Err(error) = setting_write(&core, &FOLIO_NOTES_WIDTH, &list_width) {
            tracing::error!(%error, "could not save the notes list width");
        }
    })
    .detach();
}

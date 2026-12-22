use glyph_core::{
    Core,
    api::{InterfaceState, interface_state_load, interface_state_update},
};
use gpui::{App, AppContext as _};

use super::core;
use crate::ui::RecentIcons;

pub(super) fn load(core: &Core) -> InterfaceState {
    interface_state_load(core).unwrap_or_else(|error| {
        tracing::error!(%error, "could not read the interface state");
        InterfaceState::default()
    })
}

pub(super) fn apply(state: InterfaceState, cx: &mut App) {
    let icons = state.recent_icon_ids.into_iter().map(Into::into).collect();
    cx.set_global(RecentIcons(icons));
    cx.observe_global::<RecentIcons>(|cx| {
        let icons = cx.global::<RecentIcons>().0.iter();
        let icons: Vec<String> = icons.map(ToString::to_string).collect();
        update_interface_state(cx, move |state| state.recent_icon_ids = icons);
    })
    .detach();
}

pub fn update_interface_state(cx: &App, change: impl FnOnce(&mut InterfaceState) + Send + 'static) {
    let core = core(cx).clone();
    cx.background_spawn(async move {
        if let Err(error) = interface_state_update(&core, change) {
            tracing::error!(%error, "could not save the interface state");
        }
    })
    .detach();
}

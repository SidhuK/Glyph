use futures::StreamExt as _;
use glyph_core::{Core, CoreEvent, CoreEventEnvelope};
use gpui::{App, AppContext as _, Entity, EventEmitter, Global};

use super::settings;

pub struct CoreEvents;

impl EventEmitter<CoreEventEnvelope> for CoreEvents {}

struct Events(Entity<CoreEvents>);

impl Global for Events {}

pub fn core_events(cx: &App) -> Entity<CoreEvents> {
    cx.global::<Events>().0.clone()
}

pub(super) fn init(core: &Core, cx: &mut App) {
    let events = cx.new(|_| CoreEvents);
    cx.subscribe(&events, |_, envelope, cx| match &envelope.event {
        CoreEvent::SettingsUpdated(_) | CoreEvent::SpaceSession { .. } => settings::reload(cx),
        CoreEvent::SpaceRegistryUpdated => settings::reload_registered_spaces(cx),
        _ => {}
    })
    .detach();
    let mut received = core.subscribe();
    let target = events.downgrade();
    cx.spawn(async move |cx| {
        while let Some(envelope) = received.next().await {
            if target.update(cx, |_, cx| cx.emit(envelope)).is_err() {
                break;
            }
        }
    })
    .detach();
    cx.set_global(Events(events));
}

use gpui::{App, AppContext as _, Entity, EntityId, EventEmitter, Global, SharedString};

pub struct CollectionSignal;

#[derive(Clone, Debug)]
pub struct CollectionChanged {
    pub source: EntityId,
    pub space: SharedString,
}

impl EventEmitter<CollectionChanged> for CollectionSignal {}

struct Shared(Entity<CollectionSignal>);

impl Global for Shared {}

pub fn init(cx: &mut App) {
    let signal = cx.new(|_| CollectionSignal);
    cx.set_global(Shared(signal));
}

impl CollectionSignal {
    pub fn global(cx: &App) -> Entity<Self> {
        cx.global::<Shared>().0.clone()
    }
}

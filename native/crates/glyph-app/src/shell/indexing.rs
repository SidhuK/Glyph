use glyph_core::{CoreEvent, api::index_sync, index::IndexProgress};
use gpui::{AppContext as _, Context, Entity, SharedString, Subscription, Task};

use super::{SpaceChanges, SpaceEvent};
use crate::{
    app::{core, core_events},
    careful::careful,
};

pub struct Indexing {
    progress: Option<IndexProgress>,
    running: Option<Task<()>>,
    _events: Subscription,
}

impl Indexing {
    pub(super) fn start(
        window: SharedString,
        changes: &Entity<SpaceChanges>,
        cx: &mut Context<Self>,
    ) -> Self {
        let events = cx.subscribe(&core_events(cx), |indexing, _, envelope, cx| {
            if let CoreEvent::IndexProgress(progress) = &envelope.event {
                indexing.progress = Some(progress.clone());
                cx.notify();
            }
        });
        let core = core(cx).clone();
        let synced = cx.background_spawn(async move { careful(|| index_sync(&core, &window)) });
        let changes = changes.downgrade();
        let running = cx.spawn(async move |indexing, cx| {
            let has_news = match synced.await {
                Ok(result) => result.indexed > 0,
                Err(error) => {
                    tracing::warn!(%error, "the index will be updated when the space opens again");
                    false
                }
            };
            let finished = indexing.update(cx, |indexing, cx| {
                indexing.running = None;
                cx.notify();
            });
            if finished.is_ok() && has_news {
                let told = changes.update(cx, |_, cx| cx.emit(SpaceEvent::Indexed));
                if let Err(error) = told {
                    tracing::debug!(%error, "the space closed while it was indexed");
                }
            }
        });
        Self {
            progress: None,
            running: Some(running),
            _events: events,
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }

    pub fn progress(&self) -> Option<&IndexProgress> {
        self.progress.as_ref()
    }
}

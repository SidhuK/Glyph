use glyph_core::{
    CoreEvent,
    api::SpaceChange,
    space_changes::{
        PathChange, SPACE_CHANGE_BATCH, SpaceChangeQueue, SpaceRefresh, space_follow_path_changes,
    },
};
use gpui::{AppContext as _, Context, Entity, EventEmitter, SharedString, Subscription, Task};

use super::{DatabaseRequest, Navigation};
use crate::app::{core, core_events};

pub struct SpaceChanges {
    window: SharedString,
    space: SharedString,
    navigation: Entity<Navigation>,
    queue: SpaceChangeQueue,
    batch: Option<Task<()>>,
    _events: Subscription,
}

#[derive(Clone, Debug)]
pub enum SpaceEvent {
    Changed(SpaceRefresh),
    Indexed,
}

impl EventEmitter<SpaceEvent> for SpaceChanges {}

impl SpaceChanges {
    pub(super) fn new(
        window: SharedString,
        space: SharedString,
        navigation: Entity<Navigation>,
        cx: &mut Context<Self>,
    ) -> Self {
        let events = cx.subscribe(&core_events(cx), |changes, _, envelope, cx| {
            if !envelope.target.reaches(&changes.window) {
                return;
            }
            match &envelope.event {
                CoreEvent::SpaceChanged(change) => changes.push(change.clone(), cx),
                CoreEvent::OpenCollection { id } => {
                    let request = DatabaseRequest::Open(id.clone().into());
                    changes.navigation.update(cx, |navigation, cx| {
                        navigation.request_database(request, cx);
                    });
                }
                _ => {}
            }
        });
        Self {
            window,
            space,
            navigation,
            queue: SpaceChangeQueue::default(),
            batch: None,
            _events: events,
        }
    }

    fn push(&mut self, change: SpaceChange, cx: &mut Context<Self>) {
        if !self.queue.push(change) {
            return;
        }
        self.batch = Some(cx.spawn(async move |changes, cx| {
            cx.background_executor().timer(SPACE_CHANGE_BATCH).await;
            let taken = changes.update(cx, |changes, cx| changes.take(cx));
            if let Err(error) = taken {
                tracing::debug!(%error, "the space closed before its changes were read");
            }
        }));
    }

    fn take(&mut self, cx: &mut Context<Self>) {
        let refresh = self.queue.take(&self.space);
        if refresh.is_empty() {
            return;
        }
        self.follow(&refresh.path_changes, cx);
        cx.emit(SpaceEvent::Changed(refresh));
    }

    fn follow(&mut self, changes: &[PathChange], cx: &mut Context<Self>) {
        if changes.is_empty() {
            return;
        }
        self.navigation.update(cx, |navigation, cx| {
            for change in changes {
                navigation.follow(change, cx);
            }
        });
        let core = core(cx).clone();
        let (window, space) = (self.window.clone(), self.space.clone());
        let changes = changes.to_vec();
        cx.background_spawn(async move {
            if let Err(error) = space_follow_path_changes(&core, &window, &space, &changes) {
                tracing::error!(%error, "pins and recent files did not follow a moved file");
            }
        })
        .detach();
    }
}

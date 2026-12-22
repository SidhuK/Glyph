use std::time::Duration;

use glyph_core::{
    Core,
    workspace::{WorkspaceSession, workspace_session_save},
};
use gpui::{App, AppContext as _, Context, Entity, SharedString, Subscription, Task, WeakEntity};

use super::Navigation;
use crate::app::{SaveRegistration, Saves, core};

const SAVE_DELAY: Duration = Duration::from_millis(250);

pub(super) struct SessionSaver {
    navigation: Entity<Navigation>,
    space: SharedString,
    saved: WorkspaceSession,
    pending: Option<Task<()>>,
    _navigation: Subscription,
    _flush: SaveRegistration,
}

fn snapshot(navigation: &Entity<Navigation>, cx: &App) -> WorkspaceSession {
    let mut session = navigation.read(cx).tabs().session();
    session.saved_at = 0;
    session
}

fn write(core: &Core, space: &str, session: &WorkspaceSession) -> Result<(), String> {
    let mut session = session.clone();
    session.saved_at = chrono::Utc::now().timestamp_millis();
    workspace_session_save(core, space, &session)
}

impl SessionSaver {
    pub fn new(
        navigation: Entity<Navigation>,
        space: SharedString,
        saves: &Saves,
        cx: &mut Context<Self>,
    ) -> Self {
        let changes = cx.observe(&navigation, |saver, _, cx| saver.changed(cx));
        let saver: WeakEntity<Self> = cx.weak_entity();
        let flush = saves.register(move |cx| {
            saver
                .update(cx, |saver, cx| saver.save(cx))
                .unwrap_or_else(|_| Task::ready(Ok(())))
        });
        Self {
            saved: snapshot(&navigation, cx),
            navigation,
            space,
            pending: None,
            _navigation: changes,
            _flush: flush,
        }
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        if snapshot(&self.navigation, cx) == self.saved {
            return;
        }
        self.pending = Some(cx.spawn(async move |saver, cx| {
            cx.background_executor().timer(SAVE_DELAY).await;
            let Ok(save) = saver.update(cx, |saver, cx| saver.save(cx)) else {
                return;
            };
            if let Err(error) = save.await {
                tracing::error!(%error, "could not save the open tabs");
            }
        }));
    }

    fn save(&mut self, cx: &mut Context<Self>) -> Task<Result<(), String>> {
        let session = snapshot(&self.navigation, cx);
        if session == self.saved {
            return Task::ready(Ok(()));
        }
        self.saved = session.clone();
        let (core, space) = (core(cx).clone(), self.space.clone());
        cx.background_spawn(async move { write(&core, &space, &session) })
    }
}

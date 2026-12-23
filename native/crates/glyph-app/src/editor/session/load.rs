use futures::StreamExt as _;
use gpui::{AppContext as _, Context, Task};
use markraft_core::Node;

use super::{EXTERNAL_RELOAD_DELAY, NoteSession, SaveState, SessionEvent, closing};
use crate::editor::{
    EditorMode,
    host::{HostEvent, HostEvents, StoredText},
    text::{Buffer, FrontMatter},
};

pub(super) struct Opened {
    mode: EditorMode,
    front: FrontMatter,
    buffer: Buffer,
    doc: Node,
}

pub(super) fn open(mode: EditorMode, text: &str) -> Result<Opened, String> {
    let (front, body) = match mode.is_raw() {
        true => FrontMatter::unread(text),
        false => FrontMatter::split(text),
    };
    let (buffer, doc) = Buffer::open(mode, body)?;
    Ok(Opened {
        mode,
        front,
        buffer,
        doc,
    })
}

impl NoteSession {
    pub(super) fn listen(mut events: HostEvents, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            while let Some(event) = events.next().await {
                let handled = this.update(cx, |session, cx| match event {
                    HostEvent::Changed | HostEvent::Removed => session.changed_outside(cx),
                    HostEvent::LinksChanged => cx.emit(SessionEvent::LinksChanged),
                });
                if handled.is_err() {
                    return;
                }
            }
        })
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        self.set_state(SaveState::Loading, cx);
        let (host, mode) = (self.host.clone(), self.mode);
        let work = cx.background_spawn(async move {
            closing::wait_for(&host.id());
            let stored = host.read()?;
            let opened = open(mode, &stored.text)?;
            Ok::<_, String>((stored, opened))
        });
        self.loading = Some(cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |session, cx| match result {
                Ok((stored, opened)) => {
                    session.saved = stored;
                    session.adopt(opened);
                    session.settle(cx);
                    cx.emit(SessionEvent::Opened);
                }
                Err(error) => session.set_state(SaveState::Unreadable(error), cx),
            })
            .ok();
        }));
    }

    pub(super) fn still_holds(&self, held: Option<&Node>) -> bool {
        match (&self.doc, held) {
            (Some(now), Some(then)) => now.ptr_eq(then),
            (now, then) => now.is_none() && then.is_none(),
        }
    }

    pub(super) fn adopt(&mut self, opened: Opened) {
        self.mode = opened.mode;
        self.front = opened.front;
        self.buffer = Some(opened.buffer);
        self.doc = Some(opened.doc);
    }

    fn settle(&mut self, cx: &mut Context<Self>) {
        self.changed_since_save = false;
        self.autosave = None;
        self.set_state(SaveState::Saved, cx);
    }

    pub fn switch_mode(
        &mut self,
        mode: EditorMode,
        cx: &mut Context<Self>,
    ) -> Task<Result<(), String>> {
        let text = match self.text() {
            Ok(text) => text,
            Err(error) => return Task::ready(Err(error)),
        };
        if self.mode.is_raw() == mode.is_raw() {
            self.mode = mode;
            cx.emit(SessionEvent::Opened);
            return Task::ready(Ok(()));
        }
        let held = self.doc.clone();
        let work = cx.background_spawn(async move { open(mode, &text) });
        cx.spawn(async move |this, cx| {
            let opened = work.await?;
            let settled = this.update(cx, |session, cx| {
                if !session.still_holds(held.as_ref()) {
                    return false;
                }
                session.adopt(opened);
                cx.emit(SessionEvent::Opened);
                true
            });
            match settled {
                Ok(false) => {
                    let again = this.update(cx, |session, cx| session.switch_mode(mode, cx));
                    match again {
                        Ok(task) => task.await,
                        Err(_) => Ok(()),
                    }
                }
                _ => Ok(()),
            }
        })
    }

    pub fn look_at_disk(&mut self, cx: &mut Context<Self>) {
        if self.is_loaded() {
            self.changed_outside(cx);
        }
    }

    fn changed_outside(&mut self, cx: &mut Context<Self>) {
        self.reloading = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(EXTERNAL_RELOAD_DELAY).await;
            let Ok(host) = this.read_with(cx, |session, _| session.host.clone()) else {
                return;
            };
            let work = cx.background_spawn(async move { host.read().map_err(|_| host.is_gone()) });
            let read = work.await;
            this.update(cx, |session, cx| match read {
                Ok(stored) => session.take_outside_text(stored, cx),
                Err(true) => session.lost_its_file(cx),
                Err(false) => {}
            })
            .ok();
        }));
    }

    fn lost_its_file(&mut self, cx: &mut Context<Self>) {
        self.is_gone = true;
        if self.changed_since_save {
            self.schedule_autosave(cx);
        }
    }

    pub(super) fn take_outside_text(&mut self, stored: StoredText, cx: &mut Context<Self>) {
        self.is_gone = false;
        if stored.text == self.saved.text {
            self.saved.version = stored.version;
        } else if self.saving.is_some() {
            self.changed_outside(cx);
        } else if !self.changed_since_save {
            self.replace_with(stored, cx);
        }
    }

    pub fn replace_with(&mut self, stored: StoredText, cx: &mut Context<Self>) {
        let mode = self.mode;
        let text = stored.text.clone();
        let held = self.doc.clone();
        let work = cx.background_spawn(async move { open(mode, &text) });
        self.reloading = Some(cx.spawn(async move |this, cx| {
            let opened = work.await;
            this.update(cx, |session, cx| match opened {
                Ok(_) if !session.still_holds(held.as_ref()) => {}
                Ok(opened) => {
                    session.saved = stored;
                    session.adopt(opened);
                    session.settle(cx);
                    cx.emit(SessionEvent::Reloaded);
                }
                Err(error) => session.set_state(SaveState::Unreadable(error), cx),
            })
            .ok();
        }));
    }
}

use std::sync::Arc;

use futures::StreamExt as _;
use gpui::{AppContext as _, Context, Task};
use markraft_core::Node;

use super::{EXTERNAL_RELOAD_DELAY, NoteSession, OpenAs, SaveState, SessionEvent};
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
        let (host, unwritten) = (self.host.clone(), self.unwritten.clone());
        let open_as = OpenAs {
            mode: self.mode,
            raw_when_large: self.raw_when_large,
        };
        let work = cx.background_spawn(async move {
            let left = unwritten.left_by(&host.id());
            let stored = host.read()?;
            let (text, stored) = match &left {
                Some(left) => left.over(stored),
                None => (stored.text.clone(), stored),
            };
            let opened = open(open_as.mode_for(&text), &text)?;
            Ok::<_, String>((text != stored.text, stored, opened, left))
        });
        let (held, id) = (self.revision, self.host.id());
        self.loading = Some(cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |session, cx| match result {
                _ if session.is_loaded() && session.revision != held => {
                    if !session.changed_since_save && session.saving.is_none() {
                        session.load(cx);
                    }
                }
                Ok((has_edits, stored, opened, left)) => {
                    let is_shown =
                        session.is_loaded() && session.mode.is_raw() == opened.mode.is_raw();
                    session.forget_rescue();
                    session.saved = stored.into();
                    session.adopt(opened);
                    match has_edits {
                        true => session.touched(cx),
                        false => session.settle(cx),
                    }
                    if let Some(left) = left {
                        session.unwritten.let_go(&id, &left);
                    }
                    cx.emit(match is_shown {
                        true => SessionEvent::Reloaded,
                        false => SessionEvent::Opened,
                    });
                }
                Err(error) => {
                    session.set_state(SaveState::Unreadable(error), cx);
                    session.look_again(cx);
                }
            })
            .ok();
        }));
    }

    pub(super) fn adopt(&mut self, opened: Opened) {
        self.mode = opened.mode;
        self.front = opened.front;
        self.buffer = Some(opened.buffer);
        self.doc = Some(opened.doc);
        self.revision += 1;
        self.keep_draft();
    }

    fn settle(&mut self, cx: &mut Context<Self>) {
        self.changed_since_save = false;
        self.autosave = None;
        self.settled(cx);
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
            self.revision += 1;
            cx.emit(SessionEvent::Opened);
            return Task::ready(Ok(()));
        }
        let held = self.revision;
        let work = cx.background_spawn(async move { open(mode, &text) });
        cx.spawn(async move |this, cx| {
            let opened = work.await?;
            let settled = this.update(cx, |session, cx| {
                if session.revision != held {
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

    pub(super) fn look_again(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.missed_change) {
            self.changed_outside(cx);
        }
    }

    pub(super) fn changed_outside(&mut self, cx: &mut Context<Self>) {
        if self.state == SaveState::Loading {
            self.missed_change = true;
            return;
        }
        self.reloading = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(EXTERNAL_RELOAD_DELAY).await;
            let Ok((host, version)) = this.read_with(cx, |session, _| {
                (session.host.clone(), session.saved.version)
            }) else {
                return;
            };
            let asked = host.clone();
            let work = cx.background_spawn(async move { host.read().map_err(|_| host.is_gone()) });
            let read = work.await;
            this.update(cx, |session, cx| {
                if session.saving.is_none() {
                    session.accept_rescue();
                }
                if !Arc::ptr_eq(&session.host, &asked) || session.saved.version != version {
                    return session.changed_outside(cx);
                }
                let is_shown =
                    session.is_loaded() && !matches!(session.state, SaveState::Unreadable(_));
                match read {
                    Ok(_) if !is_shown => session.load(cx),
                    Ok(stored) => session.take_outside_text(stored, cx),
                    Err(true) => session.lost_its_file(cx),
                    Err(false) => {}
                }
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
            self.saved = stored.into();
            self.keep_draft();
        } else if self.changed_since_save || self.saving.is_some() {
            self.missed_change = true;
        } else {
            self.replace_with(stored, cx);
        }
    }

    pub fn replace_with(&mut self, stored: StoredText, cx: &mut Context<Self>) {
        let mode = self.mode;
        let text = stored.text.clone();
        let held = self.revision;
        let work = cx.background_spawn(async move { open(mode, &text) });
        self.reloading = Some(cx.spawn(async move |this, cx| {
            let opened = work.await;
            this.update(cx, |session, cx| match opened {
                _ if session.revision != held => {}
                Ok(opened) => {
                    session.forget_rescue();
                    session.saved = stored.into();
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

use std::{path::PathBuf, rc::Rc};

use gpui::{App, Context, SharedString, Task, WeakEntity};

use super::{NoteSession, SaveState};
use crate::{
    app::{SaveRegistration, Saves, Unsaved},
    t,
};

impl NoteSession {
    pub fn register(this: WeakEntity<Self>, saves: &Saves) -> SaveRegistration {
        let unsaved = this.clone();
        saves.register_file(
            move |cx| {
                this.update(cx, |session, cx| session.flush(cx))
                    .unwrap_or_else(|_| Task::ready(Ok(())))
            },
            move |cx| rescue(&unsaved, cx),
        )
    }

    fn refusal(&self) -> Option<SharedString> {
        match &self.state {
            SaveState::Failed(error) => Some(error.clone().into()),
            SaveState::Conflict => Some(t!("editor:conflict.pending")),
            _ => None,
        }
    }

    pub(super) fn give_up(&mut self, cx: &mut Context<Self>) {
        self.changed_since_save = false;
        self.autosave = None;
        self.failures = 0;
        self.keep_draft();
        match self.saving {
            Some(_) => self.is_given_up = true,
            None => self.load(cx),
        }
    }
}

fn rescue(session: &WeakEntity<NoteSession>, cx: &App) -> Option<Unsaved> {
    let note = session.upgrade()?;
    let held = note.read(cx);
    if !held.is_dirty() {
        return None;
    }
    let (content, discard) = (session.clone(), session.clone());
    Some(Unsaved {
        path: PathBuf::from(held.host.id().as_ref()),
        reason: held.refusal(),
        content: Rc::new(move |cx| {
            let text = content.read_with(cx, |session, _| session.text());
            let text = text.map_err(|error| error.to_string()).flatten();
            Task::ready(text.map(String::into_bytes))
        }),
        discard: Rc::new(move |cx| {
            let discarded = discard.update(cx, |session, cx| session.give_up(cx));
            if let Err(error) = discarded {
                tracing::debug!(%error, "the note closed before its edits were discarded");
            }
        }),
    })
}

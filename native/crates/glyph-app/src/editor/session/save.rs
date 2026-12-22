use gpui::{AppContext as _, Context, Task};

use super::{AUTOSAVE_DELAY, NoteSession, SaveState, SessionEvent, closing};
use crate::editor::host::{HostResult, SharedHost, StoredText, Version, WriteOutcome};

pub(super) enum Written {
    Saved(StoredText),
    Conflict(StoredText),
}

pub(super) fn write(
    host: &SharedHost,
    text: String,
    expected: Option<Version>,
) -> HostResult<Written> {
    match host.write(&text, expected)? {
        WriteOutcome::Saved(version) => Ok(Written::Saved(StoredText { text, version })),
        WriteOutcome::Conflict => {
            let found = host.read()?;
            Ok(if found.text == text {
                Written::Saved(found)
            } else {
                Written::Conflict(found)
            })
        }
    }
}

impl NoteSession {
    pub(super) fn schedule_autosave(&mut self, cx: &mut Context<Self>) {
        self.autosave = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(AUTOSAVE_DELAY).await;
            this.update(cx, |session, cx| {
                if session.state != SaveState::Conflict {
                    session.save(cx);
                }
            })
            .ok();
        }));
    }

    pub fn save(&mut self, cx: &mut Context<Self>) {
        if self.saving.is_some() || !self.changed_since_save {
            return;
        }
        self.autosave = None;
        let text = match self.text() {
            Ok(text) => text,
            Err(error) => return self.save_failed(error, cx),
        };
        if text == self.saved.text && !self.forced {
            self.changed_since_save = false;
            self.set_state(SaveState::Saved, cx);
            return;
        }
        self.changed_since_save = false;
        self.set_state(SaveState::Saving, cx);
        let host = self.host.clone();
        let expected = (!std::mem::take(&mut self.forced)).then_some(self.saved.version);
        let work = cx.background_spawn(async move { write(&host, text, expected) });
        self.saving = Some(cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |session, cx| session.wrote(result, cx))
                .ok();
        }));
    }

    fn wrote(&mut self, result: HostResult<Written>, cx: &mut Context<Self>) {
        self.saving = None;
        match result {
            Ok(Written::Saved(stored)) => {
                self.saved = stored;
                cx.emit(SessionEvent::Saved);
                if self.changed_since_save {
                    self.set_state(SaveState::Unsaved, cx);
                    self.schedule_autosave(cx);
                } else {
                    self.set_state(SaveState::Saved, cx);
                }
            }
            Ok(Written::Conflict(stored)) => {
                self.changed_since_save = true;
                self.autosave = None;
                self.set_state(SaveState::Conflict, cx);
                cx.emit(SessionEvent::Conflict(stored));
            }
            Err(error) => self.save_failed(error, cx),
        }
    }

    fn save_failed(&mut self, error: String, cx: &mut Context<Self>) {
        self.changed_since_save = true;
        self.set_state(SaveState::Failed(error.clone()), cx);
        cx.emit(SessionEvent::SaveFailed(error));
    }

    pub fn overwrite(&mut self, cx: &mut Context<Self>) {
        self.forced = true;
        self.changed_since_save = true;
        self.save(cx);
    }

    pub fn flush(&mut self, cx: &mut Context<Self>) -> Task<()> {
        self.save(cx);
        match self.saving.take() {
            Some(saving) => cx.spawn(async move |_, _| saving.await),
            None => Task::ready(()),
        }
    }

    pub(super) fn unsaved_text(&self) -> Option<String> {
        if !self.changed_since_save && self.saving.is_none() {
            return None;
        }
        match self.text() {
            Ok(text) => (text != self.saved.text).then_some(text),
            Err(error) => {
                tracing::error!(note = %self.host.id(), %error, "the last edits are lost");
                None
            }
        }
    }

    pub(super) fn closed(&mut self) {
        if let Some(text) = self.unsaved_text() {
            closing::write_in_background(self.host.clone(), text, self.saved.version);
        }
    }

    pub(super) fn quitting(&mut self) {
        if let Some(text) = self.unsaved_text() {
            closing::write_last_edits(&self.host, text, self.saved.version);
            self.changed_since_save = false;
        }
        closing::finish();
    }
}

use futures::FutureExt as _;
use gpui::{AppContext as _, Context, Task};

use super::{
    AUTOSAVE_DELAY, AUTOSAVE_LIMIT, NoteSession, SaveState, SessionEvent,
    closing::{self, LastEdits},
    outcome::Outcome,
    settle,
};
use crate::editor::host::{HostResult, SharedHost, StoredText, Version, WriteOutcome};

const CHANGED_ON_DISK: &str = "the note changed on disk";

pub(super) enum Written {
    Saved(StoredText),
    Conflict(StoredText),
}

pub(super) enum Settled {
    Saved(StoredText),
    Merged,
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

fn write_out(
    host: &SharedHost,
    text: String,
    expected: Option<Version>,
    is_gone: bool,
) -> HostResult<Written> {
    if is_gone && let WriteOutcome::Saved(version) = host.write_again(&text)? {
        return Ok(Written::Saved(StoredText { text, version }));
    }
    write(host, text, expected)
}

impl NoteSession {
    pub(super) fn notice_finished_save(&mut self, cx: &mut Context<Self>) {
        let settled = |result: &HostResult<Written>| !matches!(result, Ok(Written::Conflict(_)));
        match self.outcome.take_if(settled) {
            Some(Ok(Written::Saved(stored))) => self.wrote(Ok(Settled::Saved(stored)), cx),
            Some(Err(error)) => self.wrote(Err(error), cx),
            Some(Ok(Written::Conflict(_))) | None => {}
        }
    }

    pub(super) fn schedule_autosave(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let save_by = *self.save_by.get_or_insert(now + AUTOSAVE_LIMIT);
        if now >= save_by && self.state != SaveState::Conflict && self.saving.is_none() {
            return self.save(cx);
        }
        let delay = AUTOSAVE_DELAY.min(save_by.saturating_duration_since(now));
        self.autosave = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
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
        self.save_by = None;
        let text = match self.text() {
            Ok(text) => text,
            Err(error) => return self.save_failed(error, cx),
        };
        if text == self.saved.text && !self.forced {
            self.changed_since_save = false;
            return self.settled(cx);
        }
        self.changed_since_save = false;
        self.set_state(SaveState::Saving, cx);
        let host = self.host.clone();
        let expected = (!std::mem::take(&mut self.forced)).then_some(self.saved.version);
        self.writing = Some(text.clone());
        let is_gone = self.is_gone;
        let outcome = Outcome::default();
        self.outcome = outcome.clone();
        let work = cx.background_spawn({
            let outcome = outcome.clone();
            async move { outcome.put(write_out(&host, text, expected, is_gone)) }
        });
        let saving = cx.spawn(async move |this, cx| {
            work.await;
            let result = match outcome.take_if(|_| true) {
                Some(Ok(Written::Saved(stored))) => Ok(Settled::Saved(stored)),
                Some(Ok(Written::Conflict(found))) => settle::with_disk(&this, found, cx).await,
                Some(Err(error)) => Err(error),
                None => return,
            };
            this.update(cx, |session, cx| session.wrote(result, cx))
                .ok();
        });
        self.saving = Some(saving.shared());
    }

    fn wrote(&mut self, result: HostResult<Settled>, cx: &mut Context<Self>) {
        self.saving = None;
        self.writing = None;
        match result {
            Ok(Settled::Saved(stored)) => {
                self.saved = stored;
                self.is_gone = false;
                cx.emit(SessionEvent::Saved);
                if self.changed_since_save {
                    self.set_state(SaveState::Unsaved, cx);
                    self.schedule_autosave(cx);
                } else {
                    self.settled(cx);
                }
            }
            Ok(Settled::Merged) => {
                self.set_state(SaveState::Unsaved, cx);
                self.schedule_autosave(cx);
            }
            Ok(Settled::Conflict(stored)) => {
                self.changed_since_save = true;
                self.autosave = None;
                self.set_state(SaveState::Conflict, cx);
                cx.emit(SessionEvent::Conflict(stored));
            }
            Err(error) => self.save_failed(error, cx),
        }
    }

    fn settled(&mut self, cx: &mut Context<Self>) {
        self.set_state(SaveState::Saved, cx);
        if std::mem::take(&mut self.missed_change) {
            self.changed_outside(cx);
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

    pub fn flush(&mut self, cx: &mut Context<Self>) -> Task<Result<(), String>> {
        if self.state == SaveState::Conflict {
            return Task::ready(Err(CHANGED_ON_DISK.into()));
        }
        self.save(cx);
        let saving = self.saving.clone();
        cx.spawn(async move |this, cx| {
            if let Some(saving) = saving {
                saving.await;
            }
            let state = this.read_with(cx, |session, _| session.state.clone());
            match state {
                Ok(SaveState::Failed(error)) => Err(error),
                Ok(SaveState::Conflict) => Err(CHANGED_ON_DISK.into()),
                Ok(SaveState::Unsaved) => {
                    let again = this.update(cx, |session, cx| session.flush(cx));
                    match again {
                        Ok(again) => again.await,
                        Err(_) => Ok(()),
                    }
                }
                _ => Ok(()),
            }
        })
    }

    pub fn discard(&mut self, cx: &mut Context<Self>) {
        self.changed_since_save = false;
        self.autosave = None;
        self.set_state(SaveState::Saved, cx);
    }

    fn last_edits(&self) -> Option<LastEdits> {
        if !self.changed_since_save && self.saving.is_none() {
            return None;
        }
        match self.text() {
            Ok(text) => (text != self.saved.text).then(|| LastEdits {
                text,
                saved: self.saved.clone(),
                writing: self.writing.clone(),
            }),
            Err(error) => {
                tracing::error!(note = %self.host.id(), %error, "the last edits are lost");
                None
            }
        }
    }

    pub(super) fn closed(&mut self) {
        if let Some(edits) = self.last_edits() {
            closing::write_in_background(self.host.clone(), edits);
        }
    }

    pub(super) fn quitting(&mut self) {
        if let Some(edits) = self.last_edits() {
            closing::write_last_edits(&self.host, edits);
            self.changed_since_save = false;
            self.saving = None;
        }
        closing::finish();
    }
}

use std::{sync::Arc, time::Duration};

use futures::FutureExt as _;
use gpui::{AppContext as _, Context, Task};

use super::{
    AUTOSAVE_DELAY, AUTOSAVE_LIMIT, NoteSession, RETRY_DELAY, RETRY_LIMIT, SaveState, SessionEvent,
    last_edits::LastEdits, outcome::Outcome, settle,
};
use crate::{
    careful::careful,
    editor::host::{HostResult, SharedHost, StoredText, Version, WriteOutcome},
    t,
};

pub(super) enum Written {
    Saved(StoredText),
    Conflict(StoredText),
}

pub(super) enum Settled {
    Saved(StoredText),
    Merged,
    Conflict(StoredText),
}

pub(super) fn write(host: &SharedHost, text: String, expected: Version) -> HostResult<Written> {
    careful(|| write_or_find(host, text, expected))
}

fn write_or_find(host: &SharedHost, text: String, expected: Version) -> HostResult<Written> {
    match host.write(&text, Some(expected))? {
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
    expected: Version,
    is_gone: bool,
) -> HostResult<Written> {
    if is_gone && let WriteOutcome::Saved(version) = host.write_again(&text)? {
        return Ok(Written::Saved(StoredText { text, version }));
    }
    write(host, text, expected)
}

impl NoteSession {
    pub(super) fn notice_finished_save(&mut self, cx: &mut Context<Self>) {
        let is_saved = |result: &HostResult<Written>| matches!(result, Ok(Written::Saved(_)));
        if let Some(Ok(Written::Saved(stored))) = self.outcome.take_if(is_saved) {
            self.wrote(Ok(Settled::Saved(stored)), cx);
        }
    }

    pub(super) fn schedule_autosave(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let save_by = *self.save_by.get_or_insert(now + AUTOSAVE_LIMIT);
        if now >= save_by && self.state != SaveState::Conflict && self.saving.is_none() {
            return self.start_saving(cx);
        }
        self.save_after(
            AUTOSAVE_DELAY.min(save_by.saturating_duration_since(now)),
            cx,
        );
    }

    fn save_after(&mut self, delay: Duration, cx: &mut Context<Self>) {
        self.autosave = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            this.update(cx, |session, cx| {
                if session.state != SaveState::Conflict {
                    session.start_saving(cx);
                }
            })
            .ok();
        }));
    }

    pub fn save(&mut self, cx: &mut Context<Self>) {
        self.is_asked = true;
        self.start_saving(cx);
    }

    fn start_saving(&mut self, cx: &mut Context<Self>) {
        if self.saving.is_some() || !self.changed_since_save {
            return;
        }
        self.autosave = None;
        self.save_by = None;
        self.accept_rescue();
        let text = match self.text() {
            Ok(text) => text,
            Err(error) => return self.save_failed(error, cx),
        };
        if text == self.saved.text {
            self.changed_since_save = false;
            return self.settled(cx);
        }
        self.changed_since_save = false;
        if self.failures == 0 {
            self.set_state(SaveState::Saving, cx);
        }
        let host = self.host.clone();
        let (expected, target) = (self.saved.version, host.clone());
        self.writing = Some(text.as_str().into());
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
            this.update(cx, |session, cx| match result {
                Err(_) if !Arc::ptr_eq(&session.host, &target) => {
                    session.changed_since_save = true;
                    session.wrote(Ok(Settled::Merged), cx);
                }
                result => session.wrote(result, cx),
            })
            .ok();
        });
        self.saving = Some(saving.shared());
        self.keep_draft();
    }

    fn wrote(&mut self, result: HostResult<Settled>, cx: &mut Context<Self>) {
        self.saving = None;
        self.writing = None;
        if std::mem::take(&mut self.is_given_up) {
            return self.give_up(cx);
        }
        let result = match self.accept_rescue() {
            true => {
                self.changed_since_save = true;
                Ok(Settled::Merged)
            }
            false => result,
        };
        if result.is_ok() {
            self.failures = 0;
            self.is_asked = false;
        }
        match result {
            Ok(Settled::Saved(stored)) => {
                self.saved = stored.into();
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
        self.keep_draft();
    }

    pub(super) fn settled(&mut self, cx: &mut Context<Self>) {
        self.failures = 0;
        self.keep_draft();
        self.set_state(SaveState::Saved, cx);
        self.look_again(cx);
    }

    fn save_failed(&mut self, error: String, cx: &mut Context<Self>) {
        self.changed_since_save = true;
        self.keep_draft();
        self.set_state(SaveState::Failed(error.clone()), cx);
        let is_news = std::mem::take(&mut self.is_asked) || self.failures == 0;
        self.save_after(
            RETRY_LIMIT.min(RETRY_DELAY * 2_u32.pow(self.failures.min(8))),
            cx,
        );
        self.failures += 1;
        if is_news {
            cx.emit(SessionEvent::SaveFailed(error));
        }
    }

    pub fn overwrite(&mut self, found: StoredText, cx: &mut Context<Self>) {
        self.saved = found.into();
        self.changed_since_save = true;
        self.save(cx);
    }

    pub fn give_way_to(&mut self, found: StoredText, cx: &mut Context<Self>) {
        self.changed_since_save = false;
        self.autosave = None;
        self.missed_change = true;
        self.keep_draft();
        self.replace_with(found, cx);
    }

    pub fn flush(&mut self, cx: &mut Context<Self>) -> Task<Result<(), String>> {
        if self.state == SaveState::Conflict {
            return Task::ready(Err(t!("editor:conflict.title").to_string()));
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
                Ok(SaveState::Conflict) => Err(t!("editor:conflict.title").to_string()),
                Ok(SaveState::Unsaved | SaveState::Saving) => {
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

    fn last_edits(&mut self) -> Option<LastEdits> {
        self.accept_rescue();
        if !self.changed_since_save && self.saving.is_none() {
            return None;
        }
        match self.text() {
            Ok(text) => (self.saving.is_some() || text != self.saved.text).then(|| LastEdits {
                text,
                saved: StoredText::clone(&self.saved),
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
            self.unwritten.write_in_background(self.host.clone(), edits);
            self.draft.clear();
        }
    }

    pub(super) fn quitting(&mut self) {
        if let Some(edits) = self.last_edits() {
            self.unwritten.write(&self.host, &edits);
            self.changed_since_save = false;
            self.saving = None;
            self.keep_draft();
        }
        self.unwritten.finish_note(&self.host.id());
    }
}

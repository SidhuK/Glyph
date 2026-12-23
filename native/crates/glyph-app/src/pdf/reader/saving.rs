use std::time::Duration;

use futures::{FutureExt as _, future::Shared};
use glyph_core::api::{etag_for, space_write_pdf};
use gpui::{App, Context, SharedString, Task};

use super::{Reader, ReaderEvent, text_note::TextDraft};
use crate::{pdf::notes::changed_pages, t};

type Write = Shared<Task<Result<String, String>>>;

const SAVE_DELAY: Duration = Duration::from_millis(800);

pub struct Saving {
    etag: String,
    edited: u64,
    saved: u64,
    error: Option<SharedString>,
    waiting: Option<Task<()>>,
    writing: Option<Write>,
    running: Option<Shared<Task<()>>>,
}

impl Saving {
    pub fn new(etag: String) -> Self {
        Self {
            etag,
            edited: 0,
            saved: 0,
            error: None,
            waiting: None,
            writing: None,
            running: None,
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.edited != self.saved
    }

    pub fn forget_edits(&mut self) {
        *self = Self::new(String::new());
    }

    pub fn error(&self) -> Option<&SharedString> {
        self.error.as_ref()
    }
}

impl Reader {
    pub fn is_settled(&self) -> bool {
        !self.saving.is_dirty() && self.saving.running.is_none() && self.draft.is_none()
    }

    pub fn etag(&self) -> &str {
        &self.saving.etag
    }

    pub(super) fn mark_dirty(&self, cx: &mut Context<Self>) {
        let dirty = self.saving.is_dirty() || self.has_typing(cx);
        let path = self.path.clone();
        self.context.navigation.update(cx, |navigation, cx| {
            navigation.set_dirty(&path, dirty, cx);
        });
    }

    pub(super) fn change(
        &mut self,
        edit: impl FnOnce(&mut crate::pdf::notes::Notes) -> bool,
        cx: &mut Context<Self>,
    ) {
        let before = self.notes.shown();
        if !edit(&mut self.notes) {
            return;
        }
        self.saving.edited += 1;
        self.saving.error = None;
        self.redraw(changed_pages(&before, &self.notes.shown()));
        self.mark_dirty(cx);
        self.save_later(cx);
        cx.notify();
    }

    pub(super) fn redraw(&mut self, pages: Vec<usize>) {
        self.edition += 1;
        self.stale
            .extend(pages.into_iter().map(|page| (page, self.edition)));
        let hidden = self.draft.as_ref().and_then(TextDraft::note);
        drop(self.engine.change(self.notes.changes(hidden)));
    }

    pub(super) fn save_later(&mut self, cx: &mut Context<Self>) {
        self.saving.waiting = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAVE_DELAY).await;
            this.update(cx, |reader, cx| reader.save(cx)).ok();
        }));
    }

    pub(super) fn save(&mut self, cx: &mut Context<Self>) {
        if !self.saving.is_dirty() || self.saving.running.is_some() || self.draft.is_some() {
            return;
        }
        self.saving.waiting = None;
        self.saving.error = None;
        let edited = self.saving.edited;
        let written = self.write(None, cx).shared();
        self.saving.writing = Some(written.clone());
        let running = cx.spawn(async move |this, cx| {
            let written = written.await;
            this.update(cx, |reader, cx| reader.wrote(edited, written, cx))
                .ok();
        });
        self.saving.running = Some(running.shared());
        cx.notify();
    }

    fn write(&self, after: Option<Write>, cx: &App) -> Task<Result<String, String>> {
        let (access, path) = (self.context.access(), self.path.to_string());
        let (bytes, mut etag) = (self.engine.bytes(), self.saving.etag.clone());
        cx.background_executor().spawn(async move {
            let bytes = bytes.await?;
            if let Some(Ok(newer)) = match after {
                Some(after) => Some(after.await),
                None => None,
            } {
                etag = newer;
            }
            if etag_for(&bytes) == etag {
                return Ok(etag);
            }
            let written = space_write_pdf(&access.core, &access.window, path, &bytes, etag)?;
            Ok(written.etag)
        })
    }

    fn wrote(&mut self, edited: u64, written: Result<String, String>, cx: &mut Context<Self>) {
        self.saving.running = None;
        self.saving.writing = None;
        match written {
            Ok(etag) => {
                self.saving.etag = etag;
                self.saving.saved = edited;
                if self.saving.is_dirty() {
                    self.save_later(cx);
                } else {
                    cx.emit(ReaderEvent::Settled);
                }
            }
            Err(error) => {
                self.saving.error = Some(t!("pdf.saveError", message = error));
            }
        }
        self.mark_dirty(cx);
        cx.notify();
    }

    pub fn flush(&mut self, cx: &mut Context<Self>) -> Task<Result<(), String>> {
        self.finish_writing(cx);
        self.leave_comment(cx);
        self.save(cx);
        let running = self.saving.running.clone();
        cx.spawn(async move |this, cx| {
            let Some(running) = running else {
                return Ok(());
            };
            running.await;
            let again = this.update(cx, |reader, cx| match reader.saving.error.clone() {
                Some(error) => Task::ready(Err(error.to_string())),
                None => reader.flush(cx),
            });
            match again {
                Ok(again) => again.await,
                Err(_) => Ok(()),
            }
        })
    }

    pub(super) fn write_last_edits(&mut self, cx: &mut App) {
        if !self.saving.is_dirty() {
            return;
        }
        let running = self.saving.writing.take();
        let written = self.write(running, cx);
        let path = self.path.clone();
        cx.background_executor()
            .spawn(async move {
                if let Err(error) = written.await {
                    tracing::error!(%path, %error, "the last PDF edits could not be saved");
                }
            })
            .detach();
    }
}

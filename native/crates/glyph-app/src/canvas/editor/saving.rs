use std::{sync::Arc, time::Duration};

use futures::{FutureExt as _, future::Shared};
use glyph_core::api::{space_write_text, unsaved_copy_create};
use gpui::{Context, SharedString, Task};

use super::document::{Canvas, CanvasState};
use crate::t;

const SAVE_DELAY: Duration = Duration::from_millis(500);

#[derive(Clone)]
pub struct Disk {
    pub text: Arc<str>,
    pub etag: String,
    pub mtime_ms: u64,
}

#[derive(Default)]
pub struct Saving {
    edited: u64,
    saved: u64,
    error: Option<SharedString>,
    refused: Option<Arc<str>>,
    waiting: Option<Task<()>>,
    running: Option<Shared<Task<()>>>,
}

impl Saving {
    pub fn is_dirty(&self) -> bool {
        self.edited != self.saved
    }

    pub fn error(&self) -> Option<&SharedString> {
        self.error.as_ref()
    }

    pub fn refused(&self) -> Option<&Arc<str>> {
        self.refused.as_ref()
    }

    pub fn give_up(&mut self) {
        self.error = None;
        self.refused = None;
    }

    pub fn allows_reload(&self) -> bool {
        self.running.is_none() && (!self.is_dirty() || self.error.is_some())
    }

    pub fn forget_edits(&mut self) {
        self.saved = self.edited;
        self.waiting = None;
    }
}

impl Canvas {
    fn show_dirty(&self, cx: &mut Context<Self>) {
        let (path, dirty) = (self.path.clone(), self.saving.is_dirty());
        self.context.navigation.update(cx, |navigation, cx| {
            navigation.set_dirty(&path, dirty, cx);
        });
    }

    pub(super) fn changed(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.state, CanvasState::Shown) {
            return;
        }
        self.saving.edited += 1;
        if self.saving.error.take().is_some() {
            cx.notify();
        }
        self.show_dirty(cx);
        self.save_later(cx);
    }

    pub(super) fn save_later(&mut self, cx: &mut Context<Self>) {
        self.saving.waiting = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAVE_DELAY).await;
            this.update(cx, |canvas, cx| canvas.save(cx)).ok();
        }));
    }

    pub(super) fn save(&mut self, cx: &mut Context<Self>) {
        let is_shown = matches!(self.state, CanvasState::Shown);
        if !is_shown || !self.saving.is_dirty() || self.saving.running.is_some() {
            return;
        }
        let Some(disk) = self.disk.clone() else {
            return;
        };
        self.saving.waiting = None;
        self.saving.error = None;
        self.saving.refused = None;
        let edited = self.saving.edited;
        let text = self.read_page(cx);
        let running = cx.spawn(async move |this, cx| {
            let mut refused = None;
            let written = async {
                let text: Arc<str> = text.await?.into();
                if text == disk.text {
                    return Ok(disk);
                }
                refused = Some(text.clone());
                let written = this.update(cx, |canvas, cx| canvas.write(text, disk.mtime_ms, cx));
                written.map_err(|error| error.to_string())?.await
            };
            let written: Result<Disk, String> = written.await;
            this.update(cx, |canvas, cx| {
                canvas.saving.refused = refused.filter(|_| written.is_err());
                canvas.wrote(edited, written, cx);
            })
            .ok();
        });
        self.saving.running = Some(running.shared());
    }

    fn write(
        &self,
        text: Arc<str>,
        base_mtime_ms: u64,
        cx: &Context<Self>,
    ) -> Task<Result<Disk, String>> {
        let path = self.path.to_string();
        self.context.run(cx, move |core, window| {
            let body = text.to_string();
            let written = space_write_text(core, window, path, body, Some(base_mtime_ms))?;
            Ok(Disk {
                text,
                etag: written.etag,
                mtime_ms: written.mtime_ms,
            })
        })
    }

    fn wrote(&mut self, edited: u64, written: Result<Disk, String>, cx: &mut Context<Self>) {
        self.saving.running = None;
        match written {
            Ok(disk) => {
                self.disk = Some(disk);
                self.saving.saved = edited;
                if self.saving.is_dirty() {
                    self.save(cx);
                }
            }
            Err(error) => self.fail_to_save(&error, cx),
        }
        self.show_dirty(cx);
        self.check_disk(cx);
        cx.notify();
    }

    pub(super) fn fail_to_save(&mut self, error: &str, cx: &mut Context<Self>) {
        self.saving.error = Some(t!("canvas.saveError", message = error));
        cx.notify();
    }

    pub fn flush(&mut self, cx: &mut Context<Self>) -> Task<Result<(), String>> {
        self.save(cx);
        let running = self.saving.running.clone();
        cx.spawn(async move |this, cx| {
            let Some(running) = running else {
                return Ok(());
            };
            running.await;
            let again = this.update(cx, |canvas, cx| match canvas.saving.error.clone() {
                Some(error) => Task::ready(Err(error.to_string())),
                None => canvas.flush(cx),
            });
            match again {
                Ok(again) => again.await,
                Err(_) => Ok(()),
            }
        })
    }

    pub(super) fn copy_refused(&mut self, cx: &Context<Self>) -> Option<Task<Result<(), String>>> {
        let text = self.saving.refused.take()?;
        let path = self.path.to_string();
        Some(self.context.run(cx, move |core, window| {
            let copy = unsaved_copy_create(core, window, &path, &text)?;
            tracing::warn!(%path, %copy, "kept the last drawing in a copy");
            Ok(())
        }))
    }

    pub(super) fn drop_edits(&mut self, cx: &mut Context<Self>) {
        self.saving.forget_edits();
        self.show_dirty(cx);
    }

    pub(super) fn moved(&mut self, path: SharedString, cx: &mut Context<Self>) {
        self.path = path;
        if self.saving.is_dirty() {
            self.show_dirty(cx);
            self.save_later(cx);
        }
    }
}

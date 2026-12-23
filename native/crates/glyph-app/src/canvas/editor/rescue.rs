use std::rc::Rc;

use futures::FutureExt as _;
use gpui::{App, Context, Task, WeakEntity};

use super::{document::Canvas, saving::Disk};
use crate::app::{SaveRegistration, Saves, Unsaved};

impl Canvas {
    pub(super) fn register(this: WeakEntity<Self>, saves: &Saves) -> SaveRegistration {
        let unsaved = this.clone();
        saves.register_file(
            move |cx| {
                this.update(cx, |canvas, cx| canvas.flush(cx))
                    .unwrap_or_else(|_| Task::ready(Ok(())))
            },
            move |cx| rescue(&unsaved, cx),
        )
    }

    fn give_up(&mut self, cx: &mut Context<Self>) {
        self.saving.give_up();
        self.drop_edits(cx);
        self.disk = self.disk.take().map(|disk| Disk {
            etag: String::new(),
            ..disk
        });
        self.check_disk(cx);
    }
}

fn rescue(canvas: &WeakEntity<Canvas>, cx: &App) -> Option<Unsaved> {
    let shown = canvas.upgrade()?;
    let held = shown.read(cx);
    if !held.saving.is_dirty() {
        return None;
    }
    let (content, discard) = (canvas.clone(), canvas.clone());
    Some(Unsaved {
        path: held.context.absolute(&held.path),
        reason: held.saving.error().cloned(),
        content: Rc::new(move |cx| {
            let text = content.update(cx, |canvas, cx| match canvas.saving.refused() {
                Some(text) => Task::ready(Ok(text.to_string())),
                None => canvas.read_page(cx),
            });
            let text = text.unwrap_or_else(|error| Task::ready(Err(error.to_string())));
            let bytes = text.map(|text| text.map(String::into_bytes));
            cx.background_executor().spawn(bytes)
        }),
        discard: Rc::new(move |cx| {
            if let Err(error) = discard.update(cx, Canvas::give_up) {
                tracing::debug!(%error, "the canvas closed before its edits were discarded");
            }
        }),
    })
}

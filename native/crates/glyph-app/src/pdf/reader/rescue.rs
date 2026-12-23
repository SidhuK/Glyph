use std::rc::Rc;

use gpui::{App, Context, Entity};

use super::{Reader, ReaderEvent};
use crate::app::Unsaved;

impl Reader {
    fn give_up(&mut self, cx: &mut Context<Self>) {
        self.draft = None;
        self.saving.forget_edits();
        self.mark_dirty(cx);
        cx.emit(ReaderEvent::Settled);
        cx.notify();
    }
}

pub fn rescue(reader: &Entity<Reader>, cx: &App) -> Option<Unsaved> {
    let held = reader.read(cx);
    if held.is_settled() {
        return None;
    }
    let (content, discard) = (reader.downgrade(), reader.downgrade());
    Some(Unsaved {
        path: held.context.absolute(&held.path),
        reason: held.saving.error().cloned(),
        content: Rc::new(move |cx| {
            let bytes = content.read_with(cx, |reader, _| reader.engine.bytes());
            cx.background_executor().spawn(async move {
                let bytes = bytes.map_err(|error| error.to_string())?.await?;
                Ok(bytes.to_vec())
            })
        }),
        discard: Rc::new(move |cx| {
            if let Err(error) = discard.update(cx, Reader::give_up) {
                tracing::debug!(%error, "the PDF closed before its edits were discarded");
            }
        }),
    })
}

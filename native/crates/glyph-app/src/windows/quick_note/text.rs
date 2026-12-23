use std::time::Duration;

use glyph_core::{api::QuickNoteDraft, note_text::count_words};
use gpui::{App, AppContext as _, Context, Task, Window};

use super::{
    QuickNote,
    draft::{store_draft, stored_draft},
};
use crate::app::core;

const DRAFT_DELAY: Duration = Duration::from_millis(900);

impl QuickNote {
    pub(super) fn restore_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let draft = stored_draft(core(cx)).unwrap_or_else(|error| {
            tracing::error!(%error, "the last quick note could not be read");
            QuickNoteDraft::default()
        });
        let due = draft.due.as_deref().and_then(|due| due.parse().ok());
        self.fields.update(cx, |fields, cx| {
            let choices = (due, draft.priority);
            fields.fill(draft.task, draft.description, choices, window, cx);
        });
        let changed = cx.observe(&self.fields, |note, _, cx| {
            if !note.fields.read(cx).title_text(cx).is_empty() {
                note.confirmation = None;
            }
            note.store_task_later(cx);
            cx.notify();
        });
        self._changes.push(changed);
    }

    pub(super) fn typed(&mut self, cx: &mut Context<Self>) {
        let text = self.text(cx);
        let (words, characters) = (count_words(&text), text.encode_utf16().count());
        if (words, characters) == (self.words, self.characters) {
            return;
        }
        (self.words, self.characters) = (words, characters);
        if characters > 0 {
            self.confirmation = None;
        }
        cx.notify();
    }

    pub(super) fn text(&self, cx: &App) -> String {
        let text = self.editor.read(cx).session().read(cx).text();
        text.map(|text| text.trim().to_owned())
            .unwrap_or_else(|error| {
                tracing::error!(%error, "the quick note cannot be read");
                String::new()
            })
    }

    pub(super) fn store_task(&self, cx: &App) -> Task<Result<(), String>> {
        let (core, fields) = (core(cx).clone(), self.fields.read(cx));
        let (due, priority) = fields.choices();
        let (task, description) = (fields.title_text(cx), fields.description_text(cx));
        cx.background_spawn(async move {
            store_draft(&core, |draft| {
                draft.task = task;
                draft.description = description;
                draft.due = due.map(glyph_core::dates::iso_date);
                draft.priority = priority;
            })
        })
    }

    pub(super) fn store_task_later(&mut self, cx: &mut Context<Self>) {
        self.storing = Some(cx.spawn(async move |note, cx| {
            cx.background_executor().timer(DRAFT_DELAY).await;
            let Ok(stored) = note.update(cx, |note, cx| note.store_task(cx)) else {
                return;
            };
            if let Err(error) = stored.await {
                tracing::error!(%error, "the task draft could not be kept");
            }
        }));
    }
}

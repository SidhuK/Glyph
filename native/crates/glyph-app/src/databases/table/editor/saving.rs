use glyph_core::api::DatabaseCellValue;
use gpui::{Context, Window};

use super::{CellEditor, CellEditorEvent, Mode, links::insertion};
use crate::databases::table::values::unique_values;

const TAGS: &str = "tags";

impl CellEditor {
    pub(super) fn close(&mut self, cx: &mut Context<Self>) {
        if !self.is_done {
            self.is_done = true;
            cx.emit(CellEditorEvent::Closed);
        }
    }

    pub(super) fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode.holds_tokens() {
            self.add_draft(window, cx);
            return self.close(cx);
        }
        self.commit(window, cx);
    }

    pub(super) fn commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self.draft(cx);
        if self.is_done {
            return;
        }
        if self.mode != Mode::Title {
            return self.commit_text(draft, cx);
        }
        if draft.trim() != self.original.trim() {
            let path = self.path.clone();
            self.collections.update(cx, |collections, cx| {
                collections.rename_row(&path, &draft, window, cx);
            });
        }
        self.close(cx);
    }

    pub(super) fn commit_text(&mut self, text: String, cx: &mut Context<Self>) {
        if self.is_done {
            return;
        }
        if text == self.original.as_ref() {
            return self.close(cx);
        }
        self.is_done = true;
        let value = DatabaseCellValue {
            value_text: Some(text),
            ..self.value.clone()
        };
        let saved = self.save(value, cx);
        cx.spawn(async move |editor, cx| {
            let saved = saved.await;
            let shown = editor.update(cx, |editor, cx| match saved {
                Ok(()) => cx.emit(CellEditorEvent::Saved),
                Err(_) => editor.is_done = false,
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the cell closed before it was saved");
            }
        })
        .detach();
    }

    fn save(
        &mut self,
        value: DatabaseCellValue,
        cx: &mut Context<Self>,
    ) -> gpui::Task<Result<(), gpui::SharedString>> {
        let column = self.column.as_ref().clone();
        self.collections.update(cx, |collections, cx| {
            collections.save_cell(&self.path, column, value, cx)
        })
    }

    fn save_tokens(&mut self, tokens: Vec<String>, cx: &mut Context<Self>) {
        let kind = match self.mode {
            Mode::Tags => TAGS,
            _ => &self.value.kind,
        };
        let kind = self.column.property_kind.as_deref().unwrap_or(kind);
        let value = DatabaseCellValue::list(kind, tokens);
        self.value.value_list.clone_from(&value.value_list);
        self.saving += 1;
        let saved = self.save(value, cx);
        cx.spawn(async move |editor, cx| {
            let is_saved = saved.await.is_ok();
            let shown = editor.update(cx, |editor, cx| {
                editor.saving -= 1;
                if !is_saved {
                    tracing::debug!("the list was put back after a failed save");
                }
                editor.follow_row(cx);
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the cell closed before its list was saved");
            }
        })
        .detach();
        cx.notify();
    }

    pub(super) fn add(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(token) = self.token(text) else {
            return;
        };
        self.input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.links = Default::default();
        let mut tokens = match self.mode {
            Mode::Tags => {
                let held = self.value.value_list.iter();
                held.map(|tag| self.token(tag).unwrap_or_else(|| tag.clone()))
                    .collect()
            }
            _ => unique_values(self.value.value_list.clone()),
        };
        if tokens
            .iter()
            .any(|held| held.to_lowercase() == token.to_lowercase())
        {
            return cx.notify();
        }
        tokens.push(token);
        self.save_tokens(tokens, cx);
    }

    pub(super) fn add_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self.draft(cx);
        self.add(&draft, window, cx);
    }

    pub(super) fn remove(&mut self, index: usize, cx: &mut Context<Self>) {
        let mut tokens = self.value.value_list.clone();
        if index < tokens.len() {
            tokens.remove(index);
            self.save_tokens(tokens, cx);
        }
    }

    pub(super) fn remove_last(&mut self, cx: &mut Context<Self>) {
        if let Some(last) = self.value.value_list.len().checked_sub(1) {
            self.remove(last, cx);
        }
    }

    pub(super) fn choose_link(
        &mut self,
        index: usize,
        completes: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(option) = self.links.options.get(index).cloned() else {
            return;
        };
        if self.mode == Mode::LinkedNotes {
            return self.add(&option.insert_text, window, cx);
        }
        let inserted = insertion(&self.draft(cx), &self.links.range, &option, completes);
        self.input.update(cx, |input, cx| {
            input.set_value(inserted.value, window, cx);
            input.set_selected_range(inserted.cursor..inserted.cursor, cx);
        });
        match inserted.is_closed {
            true => self.links = Default::default(),
            false => self.typed(cx),
        }
        cx.notify();
    }

    pub(super) fn set_draft(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.input
            .update(cx, |input, cx| input.set_value(text.to_owned(), window, cx));
        cx.notify();
    }
}

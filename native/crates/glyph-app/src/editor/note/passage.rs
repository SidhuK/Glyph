use std::ops::Range;

use gpui::{App, Context};

use super::NoteEditor;
use crate::editor::{
    edits::{insert_below, replace_passage},
    text::markdown,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passage {
    pub range: Range<usize>,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassageEdit {
    Replace,
    InsertBelow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassageRefusal {
    Changed,
    Failed,
}

impl NoteEditor {
    pub fn selected_passage(&self, cx: &App) -> Option<Passage> {
        let state = self.view.as_ref()?.read(cx).state();
        let (selection, doc) = (state.selection(), state.doc());
        let range = selection.from(doc)..selection.to(doc);
        let text = self.passage_text(&range, cx)?;
        (self.can_format(cx) && !text.is_empty()).then_some(Passage { range, text })
    }

    fn passage_text(&self, range: &Range<usize>, cx: &App) -> Option<String> {
        let doc = self.view.as_ref()?.read(cx).state().doc();
        if range.end > doc.content_size() {
            return None;
        }
        let text = doc.text_between(markdown::schema(), range.start, range.end, Some("\n"), None);
        Some(text.trim().to_owned())
    }

    pub fn edit_passage(
        &mut self,
        passage: &Passage,
        edit: PassageEdit,
        text: &str,
        cx: &mut Context<Self>,
    ) -> Result<(), PassageRefusal> {
        if !self.can_format(cx) {
            return Err(PassageRefusal::Failed);
        }
        if self.passage_text(&passage.range, cx).as_deref() != Some(passage.text.as_str()) {
            return Err(PassageRefusal::Changed);
        }
        let range = passage.range.clone();
        let is_applied = self.apply(cx, |state| match edit {
            PassageEdit::Replace => replace_passage(state, range, text),
            PassageEdit::InsertBelow => insert_below(state, range.end, text),
        });
        is_applied.then_some(()).ok_or(PassageRefusal::Failed)
    }
}

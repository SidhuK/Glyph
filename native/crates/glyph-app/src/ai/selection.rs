use gpui::{App, SharedString, WeakEntity};

use crate::{
    editor::{NoteEditor, Passage, PassageEdit, PassageRefusal},
    t,
};

#[derive(Clone, Debug)]
pub struct PassageSource {
    pub note: WeakEntity<NoteEditor>,
    pub passage: Passage,
}

impl PassageSource {
    pub fn apply(&self, edit: PassageEdit, text: &str, cx: &mut App) -> Result<(), SharedString> {
        let applied = self.note.update(cx, |note, cx| {
            note.edit_passage(&self.passage, edit, text, cx)
        });
        match applied {
            Ok(Ok(())) => Ok(()),
            Ok(Err(PassageRefusal::Failed)) => Err(t!("editor:selectionAi.applyFailed")),
            Ok(Err(PassageRefusal::Changed)) | Err(_) => {
                Err(t!("editor:selectionAi.selectionChanged"))
            }
        }
    }
}

use std::sync::Arc;

use gpui::{App, AppContext as _, Entity, SharedString, Window};

use super::{
    DocumentHost, EditorMode, EditorOptions, NoteEditor, NoteSpace, StoredText, Surface, Version,
    WriteOutcome, file::space_of, host::HostResult,
};
use crate::shell::{NotePreview, ShellContext, register_note_preview};

const READ_ONLY: &str = "This text is read-only";

struct PreviewHost {
    path: SharedString,
    text: SharedString,
    space: NoteSpace,
}

impl DocumentHost for PreviewHost {
    fn id(&self) -> SharedString {
        self.path.clone()
    }

    fn read(&self) -> HostResult<StoredText> {
        Ok(StoredText {
            text: self.text.to_string(),
            version: Version(0),
        })
    }

    fn write(&self, _: &str, _: Option<Version>) -> HostResult<WriteOutcome> {
        Err(READ_ONLY.into())
    }

    fn keep_copy(&self, _: &str) -> HostResult<String> {
        Err(READ_ONLY.into())
    }

    fn picture(&self, source: &str) -> HostResult<Vec<u8>> {
        self.space.picture(source)
    }

    fn space(&self) -> Option<&NoteSpace> {
        Some(&self.space)
    }
}

pub fn note_preview(
    context: &ShellContext,
    note: &NotePreview,
    window: &mut Window,
    cx: &mut App,
) -> Entity<NoteEditor> {
    let host = Arc::new(PreviewHost {
        path: note.path.clone(),
        text: note.text.clone(),
        space: space_of(context, &note.path),
    });
    let options = EditorOptions {
        surface: Surface::Inline,
        mode: EditorMode::Preview,
        read_only: true,
        highlight: note.highlight.clone(),
        ..EditorOptions::default()
    };
    cx.new(|cx| NoteEditor::new(host, options, window, cx))
}

pub fn init(cx: &mut App) {
    register_note_preview(cx, note_preview);
}

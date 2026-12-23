use std::sync::Arc;

use gpui::{App, AppContext as _, Entity, Window};

use super::{EditorMode, EditorOptions, NoteEditor, Surface, file::space_of, host::TextHost};
use crate::shell::{NotePreview, ShellContext, register_note_preview};

pub fn fixed_note(
    context: &ShellContext,
    note: &NotePreview,
    surface: Surface,
    window: &mut Window,
    cx: &mut App,
) -> Entity<NoteEditor> {
    let host = Arc::new(TextHost {
        path: note.path.clone(),
        text: note.text.clone(),
        space: Some(space_of(context, &note.path)),
    });
    let options = EditorOptions {
        surface,
        mode: EditorMode::Preview,
        read_only: true,
        highlight: note.highlight.clone(),
        ..EditorOptions::default()
    };
    cx.new(|cx| NoteEditor::new(host, options, window, cx))
}

pub fn note_preview(
    context: &ShellContext,
    note: &NotePreview,
    window: &mut Window,
    cx: &mut App,
) -> Entity<NoteEditor> {
    fixed_note(context, note, Surface::Excerpt, window, cx)
}

pub fn init(cx: &mut App) {
    register_note_preview(cx, note_preview);
}

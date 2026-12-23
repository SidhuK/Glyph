use glyph_core::workspace::links::LinkedFile;
use gpui::{Context, Window};
use markraft_core::kind::Codecs as _;

use super::{NoteEditor, NoteEvent};
use crate::{
    editor::{dialogs::ExtractDialog, space::Extracted, text::NoteCodecs},
    t,
    ui::{Toast, ToastKind},
};

impl NoteEditor {
    pub fn selected_markdown(&self, cx: &gpui::App) -> Option<String> {
        let view = self.view.as_ref()?.read(cx);
        let state = view.state();
        if state.selection().is_empty(state.doc()) {
            return None;
        }
        let markdown = NoteCodecs::default().to_markup(&view.selection_slice())?;
        let markdown = markdown.trim();
        (!markdown.is_empty()).then(|| markdown.to_owned())
    }

    pub(super) fn ask_to_extract(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(space) = self.space(cx) else {
            Toast::new(ToastKind::Error, t!("editor:extract.needsNote")).show(window, cx);
            return;
        };
        let Some(markdown) = self.selected_markdown(cx) else {
            Toast::new(ToastKind::Error, t!("editor:extract.selectFirst")).show(window, cx);
            return;
        };
        ExtractDialog::open(cx.weak_entity(), space, markdown, window, cx);
    }

    pub fn extracted(&mut self, created: Extracted, window: &mut Window, cx: &mut Context<Self>) {
        let replaced = self.insert_markdown(&format!("[[{}]]", created.title), cx);
        self.focus_text(window, cx);
        let note = cx.weak_entity();
        let path = gpui::SharedString::from(created.path);
        let toast = if replaced {
            Toast::success(t!("editor:extract.done"))
        } else {
            Toast::error(t!("editor:extract.notReplaced"))
        };
        toast
            .description(created.title)
            .action(t!("editor:extract.open"), move |_, cx| {
                note.update(cx, |_, cx| {
                    cx.emit(NoteEvent::OpenNote(LinkedFile {
                        path: path.to_string(),
                        place: None,
                        is_new: true,
                    }))
                })
                .ok();
            })
            .show(window, cx);
    }

    pub fn insert_markdown(&mut self, markdown: &str, cx: &mut Context<Self>) -> bool {
        let Some(slice) = NoteCodecs::default().from_markup(markdown) else {
            return false;
        };
        self.edit_view(cx, |view, cx| {
            view.run_command(&markraft_core::commands::replace_selection(slice), cx)
        })
    }
}

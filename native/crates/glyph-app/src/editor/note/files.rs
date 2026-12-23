use std::path::PathBuf;

use gpui::{
    AppContext as _, ClipboardEntry, ClipboardItem, Context, ExternalPaths, Image, Task, Window,
};
use markraft_core::{EditorState, Node};

use super::NoteEditor;
use crate::{
    editor::{NoteSpace, space::Attachment, text::markdown},
    platform::{FilePicker, PICTURES, Pick},
    t,
    ui::report_error,
};

type Attaching = Task<Result<Vec<Attachment>, String>>;

fn save_pictures(space: &NoteSpace, pictures: &[Image]) -> Result<Vec<Attachment>, String> {
    pictures
        .iter()
        .map(|picture| space.save_picture(picture.format.mime_type(), &picture.bytes, None))
        .collect()
}

impl NoteEditor {
    pub(super) fn pick_pictures(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(space) = self.space_for_files(window, cx) else {
            return;
        };
        let picked = FilePicker {
            prompt: Some(t!("editor:ribbon.imageFilter")),
            pick: Pick::Files(PICTURES),
            folder: None,
            multiple: true,
        }
        .open(cx);
        let work = cx.spawn(async move |_, cx| {
            let paths = picked.await?;
            cx.background_spawn(async move { space.attach_pictures(paths) })
                .await
        });
        self.attach(work, t!("editor:ribbon.imageFailed"), window, cx);
    }

    pub(super) fn paste_files(
        &mut self,
        item: &ClipboardItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(space) = self.space_for_files(window, cx) else {
            return;
        };
        let mut pictures = Vec::new();
        let mut files = Vec::new();
        for entry in item.entries() {
            match entry {
                ClipboardEntry::Image(picture) => pictures.push(picture.clone()),
                ClipboardEntry::ExternalPaths(paths) => files.extend_from_slice(paths.paths()),
                ClipboardEntry::String(_) => {}
            }
        }
        let work = space.run(cx, move |space| {
            let mut attached = save_pictures(space, &pictures)?;
            attached.extend(space.attach_files(files)?);
            Ok(attached)
        });
        self.attach(work, t!("editor:note.attachFailed"), window, cx);
    }

    pub(super) fn dropped(
        &mut self,
        paths: &ExternalPaths,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_edit() {
            return;
        }
        let Some(space) = self.space_for_files(window, cx) else {
            return;
        };
        let point = window.mouse_position();
        self.edit_view(cx, |view, cx| {
            let caret = markraft_core::Selection::cursor(view.position_at(point));
            let place = markraft_core::TransactionSpec::new().selection(caret);
            view.dispatch([place], cx);
        });
        let files: Vec<PathBuf> = paths.paths().to_vec();
        let work = space.run(cx, move |space| space.attach_files(files));
        self.attach(work, t!("editor:note.attachFailed"), window, cx);
        self.focus_text(window, cx);
    }

    fn space_for_files(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<NoteSpace> {
        let space = self.space(cx);
        if space.is_none() {
            let reason = t!("editor:ribbon.imageNeedsNote");
            report_error(t!("editor:note.attachFailed"), &reason, window, cx);
        }
        space
    }

    fn attach(
        &mut self,
        work: Attaching,
        failed: gpui::SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            let attached = work.await;
            this.update_in(cx, |note, window, cx| match attached {
                Ok(attached) if attached.is_empty() => {}
                Ok(attached) => {
                    let sources: Vec<String> =
                        attached.iter().map(Attachment::to_markdown).collect();
                    note.insert_files(&sources.join(" "), cx);
                }
                Err(error) => report_error(failed, &error, window, cx),
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn insert_files(&mut self, markdown: &str, cx: &mut Context<Self>) {
        if self.mode.is_raw() {
            let insert = markraft_core::commands::insert_text(markdown);
            self.edit_view(cx, |view, cx| view.run_command(&insert, cx));
            return;
        }
        self.insert_markdown(markdown, cx);
        self.edit_view(cx, |view, cx| {
            if stands_after_pictures(view.state()) {
                view.run_command(&markraft_core::commands::split_block(), cx);
            }
        });
    }
}

fn stands_after_pictures(state: &EditorState) -> bool {
    let doc = state.doc();
    let Ok(caret) = doc.resolve(state.selection().head(doc)) else {
        return false;
    };
    let line = caret.parent();
    let is_picture = |node: &Node| Some(node.type_id()) == markdown::types().image;
    caret.depth() == 1
        && caret.pos() == caret.end(1)
        && line.children().any(is_picture)
        && line
            .children()
            .all(|node| is_picture(node) || node.text().is_some_and(|text| text.trim().is_empty()))
}

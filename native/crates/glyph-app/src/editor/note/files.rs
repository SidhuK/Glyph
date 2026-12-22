use std::path::PathBuf;

use gpui::{
    AppContext as _,    ClipboardEntry, ClipboardItem, Context, ExternalPaths, Image, PathPromptOptions,
    Task, Window,
};

use super::NoteEditor;
use crate::{
    editor::{NoteSpace, space::Attachment},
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
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(t!("editor:ribbon.imageFilter")),
        });
        let work = cx.background_spawn(async move {
            match picked.await {
                Ok(Ok(Some(paths))) => space.attach_pictures(paths),
                Ok(Ok(None)) | Err(_) => Ok(Vec::new()),
                Ok(Err(error)) => Err(error.to_string()),
            }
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

    fn space_for_files(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<NoteSpace> {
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
                    note.insert_text(&sources.join(" "), cx);
                }
                Err(error) => report_error(failed, &error, window, cx),
            })
            .ok();
        })
        .detach();
    }

    fn insert_text(&mut self, markdown: &str, cx: &mut Context<Self>) {
        if self.mode.is_raw() {
            let insert = markraft_core::commands::insert_text(markdown);
            self.edit_view(cx, |view, cx| view.run_command(&insert, cx));
        } else {
            self.insert_markdown(markdown, cx);
        }
    }
}

use std::ops::Range;

use glyph_core::{
    notes::frontmatter::split_frontmatter,
    templates::{template_from_picked_file, templates_list},
};
use gpui::{Context, PathPromptOptions, Window};

use super::NoteEditor;
use crate::{
    commands::{Command, RunCommand},
    editor::{
        edits::{Blocks, Caret, retype},
        space::NoteSpace,
    },
    t,
    ui::{Toast, report_error},
};

enum Refusal {
    Settings(gpui::SharedString),
    Failed(gpui::SharedString, String),
}

fn template_folder(space: &NoteSpace) -> Result<String, Refusal> {
    let folder = space.settings().templates.folder;
    let folder = folder.filter(|folder| !folder.trim().is_empty());
    let folder = folder
        .ok_or_else(|| Refusal::Settings(t!("editor:slash.insertTemplate.folderRequired")))?;
    let found = templates_list(space.core(), space.window(), &folder)
        .map_err(|error| Refusal::Failed(t!("editor:slash.insertTemplate.loadFailed"), error))?;
    if found.is_empty() {
        return Err(Refusal::Settings(t!(
            "editor:slash.insertTemplate.noTemplates"
        )));
    }
    Ok(folder)
}

impl NoteEditor {
    fn refuse_template(&self, refusal: Refusal, window: &mut Window, cx: &mut Context<Self>) {
        match refusal {
            Refusal::Settings(reason) => {
                Toast::error(t!("editor:slash.insertTemplate.title"))
                    .description(reason)
                    .show(window, cx);
                window.dispatch_action(Box::new(RunCommand(Command::OpenSpaceSettings)), cx);
            }
            Refusal::Failed(title, error) => report_error(title, &error, window, cx),
        }
    }

    pub(in crate::editor) fn ask_for_template(
        &mut self,
        typed: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(space) = self.space(cx) else {
            return;
        };
        let doc = self.view.as_ref().map(|view| view.read(cx).doc().clone());
        let folder = space.run(cx, template_folder);
        cx.spawn_in(window, async move |note, cx| {
            let folder = match folder.await {
                Ok(folder) => folder,
                Err(refusal) => {
                    return note.update_in(cx, |note, window, cx| {
                        note.refuse_template(refusal, window, cx);
                    });
                }
            };
            let picked = cx.update(|_, cx| {
                cx.prompt_for_paths(PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: false,
                    prompt: Some(t!("editor:slash.insertTemplate.title")),
                })
            })?;
            let picked = match picked.await {
                Ok(Ok(picked)) => picked.and_then(|paths| paths.into_iter().next()),
                Ok(Err(error)) => {
                    return note.update_in(cx, |note, window, cx| {
                        let title = t!("editor:slash.insertTemplate.loadFailed");
                        note.refuse_template(Refusal::Failed(title, error.to_string()), window, cx);
                    });
                }
                Err(_) => None,
            };
            let Some(picked) = picked else {
                return note.update_in(cx, |note, window, cx| note.focus_text(window, cx));
            };
            let read = cx.update(|_, cx| {
                space.run(cx, move |space| {
                    let entry =
                        template_from_picked_file(space.core(), space.window(), &folder, &picked)?;
                    entry
                        .map(|entry| space.filled_template(&entry.rel_path))
                        .transpose()
                })
            })?;
            let text = read.await;
            note.update_in(cx, |note, window, cx| {
                let failed = t!("editor:slash.insertTemplate.insertFailed");
                match text {
                    Ok(Some(text)) => {
                        let same =
                            note.view.as_ref().map(|view| view.read(cx).doc().clone()) == doc;
                        if !same || !note.insert_template(&text, typed, cx) {
                            let title = t!("editor:slash.insertTemplate.title");
                            Toast::error(title).description(failed).show(window, cx);
                        }
                    }
                    Ok(None) => {
                        Toast::error(t!("editor:slash.insertTemplate.title"))
                            .description(t!("editor:slash.insertTemplate.selectionInvalid"))
                            .show(window, cx);
                    }
                    Err(error) => report_error(failed, &error, window, cx),
                }
                note.focus_text(window, cx);
            })
        })
        .detach();
    }

    fn insert_template(&mut self, text: &str, typed: Range<usize>, cx: &mut Context<Self>) -> bool {
        let body = split_frontmatter(text).1.trim_matches('\n').to_owned();
        let Ok(blocks) = Blocks::parse(&body, Caret::After) else {
            return false;
        };
        if body.trim().is_empty() {
            return false;
        }
        let Some(view) = self.view.clone() else {
            return false;
        };
        view.update(cx, |view, cx| {
            view.begin_undo_group();
            retype(view, typed.start, typed.end, "", cx);
        });
        let inserted = if blocks.is_inline() {
            self.insert_markdown(&body, cx)
        } else {
            self.insert(Some(blocks), cx);
            true
        };
        view.update(cx, |view, _| view.end_undo_group());
        inserted
    }
}

use std::path::PathBuf;

use glyph_core::note_text::extract::{extracted_note_title, suggested_note_title};
use gpui::{
    AppContext as _, Context, Entity, IntoElement, PathPromptOptions, Render, SharedString,
    Subscription, WeakEntity, Window, div, prelude::*, px,
};
use gpui_component::{
    WindowExt as _,
    input::{InputEvent, InputState},
};

use super::FolderButton;
use crate::{
    editor::{NoteEditor, NoteSpace, space::Extracted},
    t,
    theme::ActiveTheme as _,
    ui::{Button, ButtonVariant, DialogSpec, TextField, report_error},
};

const WIDTH: f32 = 440.;

pub struct ExtractDialog {
    note: WeakEntity<NoteEditor>,
    space: NoteSpace,
    markdown: String,
    title: Entity<InputState>,
    folder: SharedString,
    folder_error: Option<SharedString>,
    renamed: bool,
    creating: bool,
    _title_events: Subscription,
}

impl ExtractDialog {
    pub fn open(
        note: WeakEntity<NoteEditor>,
        space: NoteSpace,
        markdown: String,
        window: &mut Window,
        cx: &mut gpui::App,
    ) {
        let dialog = cx.new(|cx| Self::new(note, space, markdown, window, cx));
        let title = dialog.read(cx).title.clone();
        let body = dialog.clone();
        DialogSpec::new(t!("editor:ribbon.extractToNote"))
            .width(px(WIDTH))
            .body(move |_, _| body.clone())
            .open(window, cx);
        title.update(cx, |title, cx| {
            title.focus(window, cx);
            title.select_all(window, cx);
        });
    }

    fn new(
        note: WeakEntity<NoteEditor>,
        space: NoteSpace,
        markdown: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let suggested = extracted_note_title(&suggested_note_title(&markdown));
        let folder = space.folder().to_owned();
        let title = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t!("editor:extract.titlePlaceholder"))
                .default_value(suggested.clone())
        });
        let events = cx.subscribe_in(&title, window, |dialog, _, event, window, cx| match event {
            InputEvent::Change => dialog.renamed = true,
            InputEvent::PressEnter { .. } => dialog.create(window, cx),
            InputEvent::Focus | InputEvent::Blur => {}
        });
        let free = space.run(cx, {
            let folder = folder.clone();
            move |space| space.free_title(&suggested, &folder)
        });
        cx.spawn_in(window, async move |this, cx| {
            let free = free.await;
            this.update_in(cx, |dialog, window, cx| match free {
                Ok(free) if !dialog.renamed => {
                    dialog.title.update(cx, |title, cx| {
                        title.set_value(free, window, cx);
                        title.select_all(window, cx);
                    });
                    dialog.renamed = false;
                }
                Ok(_) => {}
                Err(error) => report_error(t!("editor:extract.failed"), &error, window, cx),
            })
            .ok();
        })
        .detach();
        Self {
            note,
            space,
            markdown,
            title,
            folder: folder.into(),
            folder_error: None,
            renamed: false,
            creating: false,
            _title_events: events,
        }
    }

    fn choose_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.folder_error = None;
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(t!("editor:extract.folderLabel")),
        });
        cx.spawn_in(window, async move |this, cx| {
            let chosen = match chosen.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                Ok(Ok(None)) => None,
                Ok(Err(error)) => {
                    this.update(cx, |dialog, cx| dialog.folder_failed(error.to_string(), cx))
                        .ok();
                    None
                }
                Err(_) => None,
            };
            if let Some(chosen) = chosen {
                this.update(cx, |dialog, cx| dialog.use_folder(chosen, cx))
                    .ok();
            }
        })
        .detach();
    }

    fn folder_failed(&mut self, error: String, cx: &mut Context<Self>) {
        self.folder_error = Some(error.into());
        cx.notify();
    }

    fn use_folder(&mut self, chosen: PathBuf, cx: &mut Context<Self>) {
        let found = self
            .space
            .run(cx, move |space| space.folder_inside(&chosen));
        cx.spawn(async move |this, cx| {
            let found = found.await;
            this.update(cx, |dialog, cx| match found {
                Ok(folder) => {
                    dialog.folder = folder.into();
                    cx.notify();
                }
                Err(error) => {
                    tracing::warn!(%error, "the folder is not in the space");
                    dialog.folder_failed(t!("editor:extract.outsideSpace").to_string(), cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = extracted_note_title(&self.title.read(cx).value());
        if self.creating || self.title.read(cx).value().trim().is_empty() {
            return;
        }
        self.creating = true;
        cx.notify();
        let (markdown, folder) = (self.markdown.clone(), self.folder.clone());
        let work = self
            .space
            .run(cx, move |space| space.extract(&title, &folder, &markdown));
        cx.spawn_in(window, async move |this, cx| {
            let created = work.await;
            this.update_in(cx, |dialog, window, cx| {
                dialog.creating = false;
                cx.notify();
                match created {
                    Ok(created) => dialog.created(created, window, cx),
                    Err(error) => report_error(t!("editor:extract.failed"), &error, window, cx),
                }
            })
            .ok();
        })
        .detach();
    }

    fn created(&self, created: Extracted, window: &mut Window, cx: &mut Context<Self>) {
        window.close_dialog(cx);
        self.note
            .update(cx, |note, cx| note.extracted(created, window, cx))
            .ok();
    }
}

impl Render for ExtractDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let label = |text: SharedString| {
            div()
                .text_size(theme.scale.text.sm)
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme.colors.text_secondary)
                .child(text)
        };
        let field = |text| div().flex().flex_col().gap(px(6.)).child(label(text));
        let empty = self.title.read(cx).value().trim().is_empty();
        let create = if self.creating {
            t!("editor:extract.creating")
        } else {
            t!("editor:extract.create")
        };
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(field(t!("editor:extract.titleLabel")).child(TextField::new(&self.title)))
            .child(
                field(t!("editor:extract.folderLabel")).child(
                    FolderButton::new(
                        self.folder.clone(),
                        cx.listener(|dialog, _, window, cx| dialog.choose_folder(window, cx)),
                    )
                    .error(self.folder_error.clone()),
                ),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .mt(px(4.))
                    .child(
                        Button::new("extract-cancel", t!("editor:conflict.cancel"))
                            .variant(ButtonVariant::Outline)
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("extract-create", create)
                            .variant(ButtonVariant::Primary)
                            .disabled(self.creating || empty)
                            .on_click(
                                cx.listener(|dialog, _, window, cx| dialog.create(window, cx)),
                            ),
                    ),
            )
    }
}

use gpui::{AnyElement, App, Context, IntoElement as _, SharedString, Window, div, prelude::*, px};

use gpui_component::WindowExt as _;

use super::{NoteEditor, NoteEvent};
use crate::{
    editor::{EditorMode, host::StoredText, session::SaveState},
    t,
    theme::ActiveTheme as _,
    ui::{Button, ButtonVariant, DialogSpec, report_error},
};

impl NoteEditor {
    pub fn set_mode(&mut self, mode: EditorMode, window: &mut Window, cx: &mut Context<Self>) {
        if mode == self.mode || !self.is_shown() {
            return;
        }
        if self.mode.is_raw() && self.session.read(cx).is_large() {
            self.ask_about_size(mode, window, cx);
            return;
        }
        self.switch_to(mode, window, cx);
    }

    fn ask_about_size(&mut self, mode: EditorMode, window: &mut Window, cx: &mut Context<Self>) {
        let note = cx.weak_entity();
        let name = mode.label();
        DialogSpec::new(t!("editor:largeNote.title"))
            .description(t!("editor:largeNote.description", mode = name.clone()))
            .footer(move |_, _| {
                let note = note.clone();
                div()
                    .flex()
                    .gap(px(8.))
                    .child(
                        Button::new("stay-in-raw", t!("editor:largeNote.stay"))
                            .variant(ButtonVariant::Outline)
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new(
                            "leave-raw",
                            t!("editor:largeNote.open", mode = name.clone()),
                        )
                        .variant(ButtonVariant::Primary)
                        .on_click(move |_, window, cx: &mut App| {
                            window.close_dialog(cx);
                            note.update(cx, |note, cx| note.switch_to(mode, window, cx))
                                .ok();
                        }),
                    )
            })
            .open(window, cx);
    }

    fn switch_to(&mut self, mode: EditorMode, window: &mut Window, cx: &mut Context<Self>) {
        let switching = self
            .session
            .update(cx, |session, cx| session.switch_mode(mode, cx));
        cx.spawn_in(window, async move |_, cx| {
            if let Err(error) = switching.await {
                cx.update(|window, cx| {
                    report_error(t!("editor:note.modeFailed"), &error, window, cx);
                })
                .ok();
            }
        })
        .detach();
    }

    pub(super) fn ask_about_conflict(
        &mut self,
        found: StoredText,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let session = self.session.downgrade();
        DialogSpec::new(t!("editor:conflict.title"))
            .description(t!("editor:conflict.description"))
            .dismissable(false)
            .footer(move |_, _| {
                let (reload, overwrite) = (session.clone(), session.clone());
                let (theirs, found) = (found.clone(), found.clone());
                div()
                    .flex()
                    .gap(px(8.))
                    .child(
                        Button::new("conflict-cancel", t!("editor:conflict.cancel"))
                            .variant(ButtonVariant::Outline)
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("conflict-overwrite", t!("editor:conflict.overwrite"))
                            .variant(ButtonVariant::Outline)
                            .on_click(move |_, window, cx: &mut App| {
                                window.close_dialog(cx);
                                overwrite
                                    .update(cx, |session, cx| session.overwrite(found.clone(), cx))
                                    .ok();
                            }),
                    )
                    .child(
                        Button::new("conflict-reload", t!("editor:conflict.reload"))
                            .variant(ButtonVariant::Primary)
                            .on_click(move |_, window, cx: &mut App| {
                                window.close_dialog(cx);
                                reload
                                    .update(cx, |session, cx| {
                                        session.give_way_to(theirs.clone(), cx);
                                    })
                                    .ok();
                            }),
                    )
            })
            .open(window, cx);
        cx.emit(NoteEvent::Conflict);
    }

    pub(super) fn notice(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = cx.theme();
        let ink = theme.colors.text_secondary;
        let size = theme.scale.text.base;
        let line = |text| div().text_size(size).text_color(ink).child(text);
        let banner = |text: SharedString| {
            div()
                .px(px(24.))
                .py(px(8.))
                .child(line(text))
                .into_any_element()
        };
        match self.session.read(cx).state() {
            SaveState::Conflict | SaveState::Failed(_)
                if self.options.surface.shows_own_errors() =>
            {
                None
            }
            SaveState::Conflict => Some(banner(t!("editor:conflict.pending"))),
            SaveState::Failed(error) => {
                let failed = t!("editor:note.saveFailed");
                Some(banner(format!("{failed}: {error}").into()))
            }
            SaveState::Unreadable(error) => {
                let error = error.clone();
                Some(
                    div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap(px(8.))
                        .p(px(24.))
                        .child(line(t!("editor:note.unreadable")))
                        .child(
                            div()
                                .text_size(theme.scale.text.sm)
                                .text_color(theme.colors.text_tertiary)
                                .child(error),
                        )
                        .child(
                            Button::new("reload-note", t!("editor:note.tryAgain"))
                                .variant(ButtonVariant::Outline)
                                .on_click(cx.listener(|note, _, _, cx| {
                                    note.session.update(cx, |session, cx| session.load(cx));
                                })),
                        )
                        .into_any_element(),
                )
            }
            _ => None,
        }
    }
}

use glyph_core::api::PdfNote;
use gpui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Styled as _,
    Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Sizable as _, Size,
    input::{InputEvent, Textarea, TextareaState},
};

use super::Reader;
use crate::{assets::IconName, pdf::notes::NoteId, t, theme::ActiveTheme as _, ui::Icon};

const WIDTH: f32 = 520.;
const MARGIN: f32 = 32.;

pub struct CommentBar {
    note: NoteId,
    input: Entity<TextareaState>,
    _events: Subscription,
}

#[cfg(test)]
impl CommentBar {
    pub fn input(&self) -> &Entity<TextareaState> {
        &self.input
    }
}

impl Reader {
    pub(super) fn show_comment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((note, held)) = self.selected_note() else {
            return;
        };
        if self.is_text_note(note) {
            return;
        }
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .submit_on_enter(true)
                .auto_grow(1, 1)
                .placeholder(t!("pdf.commentPlaceholder"))
                .default_value(held.comment)
        });
        let events = cx.subscribe_in(&input, window, |reader, _, event, window, cx| match event {
            InputEvent::PressEnter { shift: false, .. } => {
                reader.leave_comment(cx);
                window.focus(&reader.focus, cx);
            }
            InputEvent::Blur => reader.leave_comment(cx),
            InputEvent::Change => reader.mark_dirty(cx),
            _ => {}
        });
        self.comment = Some(CommentBar {
            note,
            input,
            _events: events,
        });
    }

    pub(super) fn typed_comment(&self, cx: &App) -> Option<(NoteId, PdfNote)> {
        let bar = self.comment.as_ref()?;
        let note = self.notes.get(bar.note)?.clone();
        let comment = bar.input.read(cx).value().trim().to_owned();
        let is_new = comment != note.comment.trim();
        is_new.then_some((bar.note, PdfNote { comment, ..note }))
    }

    pub(super) fn leave_comment(&mut self, cx: &mut Context<Self>) {
        if let Some((id, note)) = self.typed_comment(cx) {
            self.change(|notes| notes.put(id, note), cx);
        }
    }

    pub(super) fn render_comment(&self, cx: &Context<Self>) -> Option<impl IntoElement> {
        let bar = self.comment.as_ref()?;
        let theme = cx.theme();
        let colors = &theme.colors;
        let width = WIDTH.min(self.width() - MARGIN);
        Some(
            div()
                .absolute()
                .top(px(12.))
                .left(px((self.width() - width) / 2.))
                .w(px(width))
                .h(px(36.))
                .px(px(12.))
                .flex()
                .items_center()
                .gap(px(8.))
                .occlude()
                .rounded(px(10.))
                .border_1()
                .border_color(colors.border_default)
                .bg(colors.bg_primary)
                .child(
                    Icon::new(IconName::Comment01Icon)
                        .size(px(14.))
                        .color(colors.text_secondary),
                )
                .child(
                    Textarea::new(&bar.input)
                        .appearance(false)
                        .with_size(Size::XSmall)
                        .ml(-Size::XSmall.input_px())
                        .flex_1()
                        .aria_label(t!("pdf.commentLabel"))
                        .text_size(theme.scale.text.sm),
                ),
        )
    }
}

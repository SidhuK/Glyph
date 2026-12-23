use glyph_core::api::{NoteShape, PdfNote, TEXT_LEADING, TEXT_NOTE_SIZE, is_plain_text, text_size};
use gpui::{
    App, AppContext as _, Context, Entity, Focusable as _, IntoElement, ParentElement as _,
    Styled as _, Subscription, Window, div, prelude::*, px, relative,
};
use gpui_component::{
    Sizable as _, Size,
    input::{InputEvent, Textarea, TextareaState},
};

use super::{Reader, editing::new_note, view::ACCENT};
use crate::pdf::{engine::PageShape, notes::NoteId};

#[cfg(target_os = "macos")]
pub const FONT: &str = "Helvetica";
#[cfg(not(target_os = "macos"))]
pub const FONT: &str = "Liberation Sans";
const LEAST_WIDTH: f32 = 24.;

struct Spot {
    page: usize,
    note: Option<NoteId>,
    corner: [f32; 2],
    size: f32,
}

pub struct TextDraft {
    spot: Spot,
    input: Entity<TextareaState>,
    _events: Subscription,
}

fn text_area([left, top]: [f32; 2], text: &str, size: f32) -> [f32; 4] {
    let (width, height) = text_size(text, size);
    [left, top, left + width.max(1.), top + height]
}

fn placed(shape: &PageShape, corner: [f32; 2], text: &str, size: f32) -> [f32; 4] {
    shape.rect_on_paper(text_area(corner, text, size))
}

impl TextDraft {
    pub fn note(&self) -> Option<NoteId> {
        self.spot.note
    }

    pub fn has_text(&self, cx: &App) -> bool {
        !self.input.read(cx).value().is_empty()
    }
}

impl Reader {
    pub(super) fn write_at(
        &mut self,
        page: usize,
        [x, y]: [f32; 2],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let corner = [x, y - TEXT_NOTE_SIZE * TEXT_LEADING / 2.];
        let spot = Spot {
            page,
            note: None,
            corner,
            size: TEXT_NOTE_SIZE,
        };
        self.start_writing(spot, "", window, cx);
    }

    pub(super) fn write_again(&mut self, id: NoteId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(note) = self.notes.get(id).cloned() else {
            return;
        };
        let NoteShape::Text { text, size } = &note.shape else {
            return;
        };
        let [left, top, ..] = self.shapes[note.page].rect_on_page(note.rect);
        let spot = Spot {
            page: note.page,
            note: Some(id),
            corner: [left, top],
            size: *size,
        };
        self.start_writing(spot, text, window, cx);
    }

    fn start_writing(
        &mut self,
        spot: Spot,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, usize::MAX)
                .soft_wrap(false)
                .default_value(text.to_owned())
        });
        let events = cx.subscribe(&input, |reader, _, event, cx| match event {
            InputEvent::Blur => reader.finish_writing(cx),
            InputEvent::Change => {
                reader.mark_dirty(cx);
                cx.notify();
            }
            _ => {}
        });
        window.focus(&input.focus_handle(cx), cx);
        self.selected = None;
        let replaced = spot.note.map(|_| spot.page);
        self.draft = Some(TextDraft {
            spot,
            input,
            _events: events,
        });
        if let Some(page) = replaced {
            self.redraw(vec![page]);
        }
        cx.notify();
    }

    pub(super) fn finish_writing(&mut self, cx: &mut Context<Self>) {
        let Some(TextDraft {
            spot: draft, input, ..
        }) = self.draft.take()
        else {
            return;
        };
        cx.notify();
        if draft.note.is_some() {
            self.redraw(vec![draft.page]);
        }
        if self.saving.is_dirty() {
            self.save_later(cx);
        }
        self.mark_dirty(cx);
        let text = input.read(cx).value().trim_end().to_owned();
        if text.trim().is_empty() {
            if let Some(id) = draft.note {
                self.change(|notes| notes.remove(id), cx);
            }
            return;
        }
        let shape = self.shapes[draft.page];
        let rect = placed(&shape, draft.corner, &text, draft.size);
        let is_drawn = is_plain_text(&text);
        let mark = NoteShape::Text {
            text,
            size: draft.size,
        };
        let held = draft.note.and_then(|id| Some((id, self.notes.get(id)?)));
        let mut selected = draft.note;
        match held {
            Some((id, held)) if held.shape == mark => self.selected = Some(id),
            Some((id, held)) => {
                let note = PdfNote {
                    rect,
                    is_drawn,
                    shape: mark,
                    ..held.clone()
                };
                self.change(|notes| notes.put(id, note), cx);
            }
            None => {
                let mut note = new_note(draft.page, &shape, rect, mark);
                note.is_drawn = is_drawn;
                self.change(
                    |notes| {
                        selected = Some(notes.add(note));
                        true
                    },
                    cx,
                );
            }
        }
        self.selected = selected;
    }

    pub(super) fn is_writing(&self, id: NoteId) -> bool {
        self.draft
            .as_ref()
            .is_some_and(|draft| draft.spot.note == Some(id))
    }

    pub(super) fn render_draft(
        &self,
        page: usize,
        unit: f32,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement> {
        let TextDraft { spot, input, .. } = self.draft.as_ref()?;
        if spot.page != page {
            return None;
        }
        let text = input.read(cx).value();
        let [left, top, right, bottom] = text_area(spot.corner, &text, spot.size);
        let (width, height) = ((right - left + spot.size) * unit, (bottom - top) * unit);
        let inset = Size::XSmall.input_px();
        Some(
            div()
                .absolute()
                .left(px(left * unit) - inset)
                .top(px(top * unit))
                .w(px(width.max(LEAST_WIDTH * unit)) + inset * 2.)
                .h(px(height))
                .occlude()
                .child(
                    Textarea::new(input)
                        .appearance(false)
                        .with_size(Size::XSmall)
                        .font_family(FONT)
                        .text_color(gpui::black())
                        .text_size(px(spot.size * unit))
                        .line_height(relative(TEXT_LEADING)),
                )
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .border_1()
                        .border_color(gpui::rgb(ACCENT)),
                ),
        )
    }
}

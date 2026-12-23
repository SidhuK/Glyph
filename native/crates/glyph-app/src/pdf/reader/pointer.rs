use glyph_core::api::{PdfLinkTarget, PdfNote};
use gpui::{
    Context, CursorStyle, DispatchPhase, Entity, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, Window, px,
};

use super::{Reader, Tool, editing::moved_area};
use crate::pdf::notes::NoteId;

const STILL: f32 = 3.;
const SCROLL_SHARE: f32 = 0.3;

pub enum Press {
    Selecting,
    Link {
        link: usize,
        from: Point<Pixels>,
    },
    Stroke {
        page: usize,
        points: Vec<[f32; 2]>,
    },
    Text {
        note: NoteId,
        from: [f32; 2],
        by: [f32; 2],
    },
}

impl Reader {
    pub(super) fn pressed(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((page, at)) = self.on_page(event.position) else {
            return;
        };
        window.prevent_default();
        let was_busy = self.draft.is_some() || self.selected.is_some();
        self.finish_writing(cx);
        window.focus(&self.focus, cx);
        self.pinned = None;
        let note = self.note_at(page, at);
        match self.tool {
            Tool::Select => self.press_to_select(event, page, at, note, window, cx),
            Tool::Highlight => {
                let is_over = self.text(page).is_some_and(|text| text.is_over(at));
                self.select(note.filter(|id| !self.is_text_note(*id)), window, cx);
                if self.selected.is_some() {
                    return;
                }
                if is_over {
                    self.start_selecting(event, page, at);
                } else {
                    let points = vec![at];
                    self.press = Some(Press::Stroke { page, points });
                }
            }
            Tool::Text => {
                let note = note.filter(|id| self.is_text_note(*id));
                match note {
                    Some(note) if event.click_count > 1 => self.write_again(note, window, cx),
                    Some(note) => {
                        self.select(Some(note), window, cx);
                        self.press = Some(Press::Text {
                            note,
                            from: at,
                            by: [0.; 2],
                        });
                    }
                    None if was_busy => self.select(None, window, cx),
                    None => self.write_at(page, at, window, cx),
                }
            }
        }
        cx.notify();
    }

    fn press_to_select(
        &mut self,
        event: &MouseDownEvent,
        page: usize,
        at: [f32; 2],
        note: Option<NoteId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(link) = self.link_at(page, at) {
            self.press = Some(Press::Link {
                link,
                from: event.position,
            });
            return;
        }
        if event.click_count == 2
            && self.can_edit()
            && let Some(note) = note
        {
            let is_text = self.is_text_note(note);
            self.selection = None;
            self.tool = if is_text { Tool::Text } else { Tool::Highlight };
            if is_text {
                self.write_again(note, window, cx);
            } else {
                self.select(Some(note), window, cx);
            }
            return;
        }
        let has_comment = |id: &NoteId| {
            let note = self.notes.get(*id);
            note.is_some_and(|note| !note.comment.is_empty())
        };
        self.pinned = note.filter(has_comment);
        self.start_selecting(event, page, at);
    }

    fn hovering(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some((page, at)) = self
            .on_page(position)
            .filter(|_| self.scroll.bounds().contains(&position))
        else {
            return;
        };
        let is_selecting = self.tool == Tool::Select;
        let hovered = self.note_at(page, at).filter(|_| is_selecting);
        let over_link = is_selecting && self.link_at(page, at).is_some();
        if (hovered, over_link) != (self.hovered, self.over_link) {
            (self.hovered, self.over_link) = (hovered, over_link);
            cx.notify();
        }
    }

    fn moved_pointer(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.press.is_none() {
            return self.hovering(event.position, cx);
        }
        self.scroll_near_edge(event.position);
        let Some((page, at)) = self.on_page(event.position) else {
            return;
        };
        match &mut self.press {
            Some(Press::Stroke { page: on, points }) if *on == page => points.push(at),
            Some(Press::Text { from, by, .. }) => *by = [at[0] - from[0], at[1] - from[1]],
            Some(Press::Selecting) => self.select_to(page, at),
            _ => return,
        }
        cx.notify();
    }

    fn scroll_near_edge(&self, position: Point<Pixels>) {
        if !matches!(self.press, Some(Press::Selecting)) {
            return;
        }
        let bounds = self.scroll.bounds();
        let above = (bounds.top() - position.y).max(px(0.));
        let below = (position.y - bounds.bottom()).max(px(0.));
        let step = f32::from(below - above) * SCROLL_SHARE;
        if step != 0. {
            self.scroll_to(None, step - f32::from(self.scroll.offset().y));
        }
    }

    fn released_pointer(
        &mut self,
        event: &MouseUpEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(press) = self.press.take() else {
            return;
        };
        match press {
            Press::Selecting => {
                let is_empty = self.selection.is_none_or(|selection| selection.is_empty());
                if is_empty {
                    self.selection = None;
                } else if self.tool == Tool::Highlight {
                    self.highlight_selection(window, cx);
                }
            }
            Press::Link { link, from } => {
                let away = event.position - from;
                if f32::from(away.x).hypot(away.y.into()) <= STILL {
                    self.follow_link(link, cx);
                }
            }
            Press::Stroke { page, points } => self.add_stroke(page, &points, window, cx),
            Press::Text { note, by, .. } => self.drop_text(note, by, cx),
        }
        cx.notify();
    }

    fn drop_text(&mut self, id: NoteId, by: [f32; 2], cx: &mut Context<Self>) {
        let Some(note) = self.notes.get(id).cloned() else {
            return;
        };
        if by[0].hypot(by[1]) < 1. {
            return;
        }
        let shape = self.shapes[note.page];
        let area = moved_area(&shape, shape.rect_on_page(note.rect), by);
        let rect = shape.rect_on_paper(area);
        self.change(|notes| notes.put(id, PdfNote { rect, ..note }), cx);
    }

    fn follow_link(&mut self, link: usize, cx: &mut Context<Self>) {
        match self.links.get(link).map(|link| link.target.clone()) {
            Some(PdfLinkTarget::Page { page, top }) => {
                let shape = self.shapes.get(page).copied();
                let below = shape
                    .zip(top)
                    .map(|(shape, top)| shape.to_page([0., top])[1]);
                self.show_place(page, below.unwrap_or(0.).max(0.), cx);
            }
            Some(PdfLinkTarget::Address(address)) => cx.open_url(&address),
            None => {}
        }
    }

    pub(super) fn cursor(&self) -> CursorStyle {
        match self.tool {
            _ if self.over_link => CursorStyle::PointingHand,
            Tool::Select => CursorStyle::IBeam,
            Tool::Highlight => CursorStyle::IBeam,
            Tool::Text => CursorStyle::Crosshair,
        }
    }
}

pub fn track(reader: &Entity<Reader>, window: &mut Window) {
    let view = reader.downgrade();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble {
            view.update(cx, |reader, cx| reader.moved_pointer(event, window, cx))
                .ok();
        }
    });
    let view = reader.downgrade();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
            view.update(cx, |reader, cx| reader.released_pointer(event, window, cx))
                .ok();
        }
    });
}

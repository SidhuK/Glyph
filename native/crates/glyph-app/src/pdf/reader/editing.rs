use glyph_core::api::{
    HIGHLIGHT_COLORS, NoteShape, PdfNote, STROKE_THICKNESS, highlight_color, quads_rect,
};
use gpui::{Context, Window};

use super::{Reader, Tool, marks::quad_of};
use crate::pdf::{engine::PageShape, notes::NoteId};

const SHORTEST_STROKE: f32 = 2.;

pub fn new_note(page: usize, shape: &PageShape, rect: [f32; 4], mark: NoteShape) -> PdfNote {
    let color = match mark {
        NoteShape::Text { .. } => [0.; 3],
        _ => highlight_color(HIGHLIGHT_COLORS[0]),
    };
    PdfNote {
        source: None,
        page,
        rect,
        shape: mark,
        color,
        rotation: (360 - shape.rotation) % 360,
        comment: String::new(),
        is_drawn: true,
    }
}

impl Reader {
    pub fn set_tool(&mut self, tool: Tool, cx: &mut Context<Self>) {
        if self.tool == tool || (tool != Tool::Select && !self.can_edit()) {
            return;
        }
        self.finish_writing(cx);
        self.tool = tool;
        self.selected = None;
        self.comment = None;
        self.pinned = None;
        cx.notify();
    }

    pub(super) fn select(
        &mut self,
        note: Option<NoteId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selected == note {
            return;
        }
        self.leave_comment(cx);
        self.selected = note;
        self.picking_color = false;
        self.show_comment(window, cx);
        cx.notify();
    }

    pub(super) fn highlight_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(selection) = self.selection.take() else {
            return;
        };
        let (start, end) = selection.ends();
        let mut added = None;
        for page in start.page..=end.page {
            let (Some((from, to)), Some(text)) = (selection.on(page), self.text(page)) else {
                continue;
            };
            let shape = self.shapes[page];
            let boxes = text.boxes(from, to);
            let quads: Vec<_> = boxes
                .into_iter()
                .map(|area| quad_of(&shape, area))
                .collect();
            if quads.is_empty() {
                continue;
            }
            let rect = quads_rect(&quads);
            let note = new_note(page, &shape, rect, NoteShape::Highlight(quads));
            self.change(
                |notes| {
                    added = Some(notes.add(note));
                    true
                },
                cx,
            );
        }
        if added.is_some() {
            self.tool = Tool::Highlight;
            self.select(added, window, cx);
        }
        cx.notify();
    }

    pub(super) fn add_stroke(
        &mut self,
        page: usize,
        points: &[[f32; 2]],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let length: f32 = points
            .windows(2)
            .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
            .sum();
        if length < SHORTEST_STROKE {
            return;
        }
        let shape = self.shapes[page];
        let points: Vec<[f32; 2]> = points.iter().map(|point| shape.to_paper(*point)).collect();
        let half = STROKE_THICKNESS / 2.;
        let rect = points.iter().fold(
            [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
            |[left, bottom, right, top], [x, y]| {
                [
                    left.min(x - half),
                    bottom.min(y - half),
                    right.max(x + half),
                    top.max(y + half),
                ]
            },
        );
        let stroke = NoteShape::Stroke {
            points,
            thickness: STROKE_THICKNESS,
        };
        let note = new_note(page, &shape, rect, stroke);
        let mut added = None;
        self.change(
            |notes| {
                added = Some(notes.add(note));
                true
            },
            cx,
        );
        self.select(added, window, cx);
    }

    pub(super) fn recolor(&mut self, color: [u8; 3], cx: &mut Context<Self>) {
        let Some((id, note)) = self.selected_note() else {
            return;
        };
        let color = highlight_color(color);
        self.change(|notes| notes.put(id, PdfNote { color, ..note }), cx);
    }

    pub(super) fn selected_note(&self) -> Option<(NoteId, PdfNote)> {
        let id = self.selected?;
        Some((id, self.notes.get(id)?.clone()))
    }

    pub(super) fn delete_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.selected.take() else {
            return;
        };
        self.comment = None;
        self.change(|notes| notes.remove(id), cx);
        window.focus(&self.focus, cx);
    }

    pub(super) fn nudge(&mut self, by: [f32; 2], cx: &mut Context<Self>) -> bool {
        let Some((id, note)) = self.selected_note() else {
            return false;
        };
        if !self.is_text_note(id) {
            return false;
        }
        let shape = self.shapes[note.page];
        let area = shape.rect_on_page(note.rect);
        let moved = moved_area(&shape, area, by);
        let rect = shape.rect_on_paper(moved);
        self.change(|notes| notes.put(id, PdfNote { rect, ..note }), cx);
        true
    }

    pub(super) fn step(
        &mut self,
        step: fn(&mut crate::pdf::notes::Notes) -> bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.finish_writing(cx);
        self.change(step, cx);
        if self.selected.is_some_and(|id| self.notes.get(id).is_none()) {
            self.selected = None;
        }
        self.comment = None;
        self.show_comment(window, cx);
    }
}

pub fn moved_area(shape: &PageShape, area: [f32; 4], [x, y]: [f32; 2]) -> [f32; 4] {
    let [left, top, right, bottom] = area;
    let x = x.clamp(-left.max(0.), (shape.width - right).max(0.));
    let y = y.clamp(-top.max(0.), (shape.height - bottom).max(0.));
    [left + x, top + y, right + x, bottom + y]
}

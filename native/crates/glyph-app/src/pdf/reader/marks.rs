use glyph_core::api::{NoteShape, PdfNote, Quad};

use gpui::Rgba;

use super::Reader;
use crate::pdf::{engine::PageShape, notes::NoteId};

fn segment_distance([x, y]: [f32; 2], [ax, ay]: [f32; 2], [bx, by]: [f32; 2]) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let length = dx * dx + dy * dy;
    let along = if length > 0. {
        (((x - ax) * dx + (y - ay) * dy) / length).clamp(0., 1.)
    } else {
        0.
    };
    (x - ax - along * dx).hypot(y - ay - along * dy)
}

const LINE_GAP: f32 = 1.;

fn is_inside([left, bottom, right, top]: [f32; 4], [x, y]: [f32; 2]) -> bool {
    (left..=right).contains(&x) && (bottom - LINE_GAP..=top + LINE_GAP).contains(&y)
}

pub fn quad_rect(quad: &Quad) -> [f32; 4] {
    glyph_core::api::quads_rect(std::slice::from_ref(quad))
}

pub fn covers(note: &PdfNote, at: [f32; 2]) -> bool {
    match &note.shape {
        NoteShape::Highlight(quads) => quads.iter().any(|quad| is_inside(quad_rect(quad), at)),
        NoteShape::Text { .. } => is_inside(note.rect, at),
        NoteShape::Stroke { points, thickness } => {
            let near = |one, other| segment_distance(at, one, other) <= thickness / 2.;
            points.windows(2).any(|pair| near(pair[0], pair[1]))
        }
    }
}

pub fn quad_of(shape: &PageShape, on_page: [f32; 4]) -> Quad {
    let [left, bottom, right, top] = shape.rect_on_paper(on_page);
    [left, top, right, top, left, bottom, right, bottom]
}

impl Reader {
    pub(super) fn note_at(&self, page: usize, at: [f32; 2]) -> Option<NoteId> {
        let paper = self.shapes[page].to_paper(at);
        self.notes
            .on_page(page)
            .rev()
            .find(|held| covers(&held.note, paper))
            .map(|held| held.id)
    }

    pub(super) fn link_at(&self, page: usize, at: [f32; 2]) -> Option<usize> {
        let paper = self.shapes[page].to_paper(at);
        self.links
            .iter()
            .position(|link| link.page == page && is_inside(link.rect, paper))
    }

    pub(super) fn is_text_note(&self, id: NoteId) -> bool {
        let shape = self.notes.get(id).map(|note| &note.shape);
        matches!(shape, Some(NoteShape::Text { .. }))
    }
}

pub fn note_color(note: &PdfNote) -> Rgba {
    let [r, g, b] = note.color;
    Rgba { r, g, b, a: 1. }
}

mod appearance;
mod document;
mod helvetica;
mod links;
mod outline;
mod read;
#[cfg(test)]
mod tests;
mod values;
mod write;

pub use document::{PdfDocument, PdfLock};
pub use helvetica::{is_plain_text, text_size};
pub use links::{PdfLink, PdfLinkTarget};

pub type PdfRef = (u32, u16);
pub type Quad = [f32; 8];

pub const HIGHLIGHT_COLORS: [[u8; 3]; 5] = [
    [0xff, 0xff, 0x98],
    [0x53, 0xff, 0xbc],
    [0x80, 0xeb, 0xff],
    [0xff, 0xcb, 0xe6],
    [0xff, 0x4f, 0x5f],
];
pub const TEXT_NOTE_SIZE: f32 = 10.;
pub const TEXT_LEADING: f32 = 1.35;
pub const STROKE_THICKNESS: f32 = 12.;

#[derive(Clone, Debug, PartialEq)]
pub enum NoteShape {
    Highlight(Vec<Quad>),
    Stroke {
        points: Vec<[f32; 2]>,
        thickness: f32,
    },
    Text {
        text: String,
        size: f32,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct PdfNote {
    pub source: Option<PdfRef>,
    pub page: usize,
    pub rect: [f32; 4],
    pub shape: NoteShape,
    pub color: [f32; 3],
    pub rotation: i64,
    pub comment: String,
    pub is_drawn: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum NoteChange {
    Put(PdfNote),
    Remove { page: usize, source: PdfRef },
}

pub fn highlight_color(color: [u8; 3]) -> [f32; 3] {
    color.map(|channel| f32::from(channel) / 255.)
}

pub fn quads_rect(quads: &[Quad]) -> [f32; 4] {
    let outer = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    quads
        .iter()
        .flatten()
        .enumerate()
        .fold(outer, |rect, (at, value)| {
            let mut rect = rect;
            let axis = at % 2;
            rect[axis] = rect[axis].min(*value);
            rect[axis + 2] = rect[axis + 2].max(*value);
            rect
        })
}

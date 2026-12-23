use std::rc::Rc;

use gpui::{Pixels, Size, px, size};

use crate::{notes::NoteItems, theme::Theme};

pub(super) const LIST_TOP: f32 = 12.;
pub(super) const ROW_MARGIN: f32 = 1.;
pub(super) const ROW_GAP: f32 = 4.;
pub(super) const ROW_PADDING: f32 = 11.;
pub(super) const TITLE_LINE: f32 = 1.32;
pub(super) const PREVIEW_LINE: f32 = 1.42;
pub(super) const PREVIEW_LINES: usize = 2;
pub(super) const CHIP_LINE: f32 = 18. / 14.;
const LIST_BOTTOM: f32 = 8.;
const NOTE_REMS: f32 = 6.5;
const FILE_REMS: f32 = 2.625;
const FILE_PADDING: f32 = 19.;
const FILE_LINE: f32 = 1.25;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct RowHeights {
    pub note: Pixels,
    pub file: Pixels,
}

impl RowHeights {
    pub fn of(theme: &Theme) -> Self {
        let (text, rem) = (theme.scale.text, theme.scale.rem);
        let title = (text.base * TITLE_LINE).max(theme.scale.icon.lg);
        let preview = text.sm * PREVIEW_LINE * PREVIEW_LINES as f32;
        let content = title + text.base * CHIP_LINE + preview;
        Self {
            note: (content + px(2. * ROW_PADDING + 2. * ROW_GAP)).max(rem * NOTE_REMS),
            file: (text.base * FILE_LINE + px(FILE_PADDING)).max(rem * FILE_REMS),
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct Rows {
    pub items: Rc<NoteItems>,
    pub heights: RowHeights,
    pub sizes: Rc<Vec<Size<Pixels>>>,
}

impl Rows {
    pub fn new(items: Rc<NoteItems>, heights: RowHeights) -> Self {
        let rows = items.items.iter().map(|item| match item.is_markdown {
            true => heights.note,
            false => heights.file,
        });
        let top = std::iter::once(px(LIST_TOP + ROW_MARGIN));
        let bottom = std::iter::once(px(LIST_BOTTOM - ROW_MARGIN));
        let sizes = top.chain(rows).chain(bottom);
        Self {
            sizes: Rc::new(sizes.map(|height| size(px(0.), height)).collect()),
            items,
            heights,
        }
    }

    pub fn index_of(&self, path: &str) -> Option<usize> {
        self.items
            .items
            .iter()
            .position(|item| item.note_path == path)
    }

    pub fn last_note(&self) -> Option<usize> {
        self.items.items.iter().rposition(|item| item.is_markdown)
    }

    pub fn offset_showing(&self, index: usize, scrolled: Pixels, height: Pixels) -> Pixels {
        let above: Pixels = self.sizes[..=index].iter().map(|size| size.height).sum();
        let top = above - px(LIST_TOP);
        let bottom = above + self.sizes[index + 1].height;
        if scrolled > top || height <= px(0.) {
            top
        } else {
            scrolled.max(bottom - height)
        }
    }
}

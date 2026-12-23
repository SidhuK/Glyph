use std::rc::Rc;

use gpui::{Pixels, Size, px, size};

use glyph_core::settings::FolioVisibility;

use super::{shape::RowShape, source::Source};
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
    title: Pixels,
    meta: Pixels,
    preview: Pixels,
    least_full: Pixels,
    line: Pixels,
}

impl RowHeights {
    pub fn of(theme: &Theme) -> Self {
        let (text, rem) = (theme.scale.text, theme.scale.rem);
        Self {
            title: (text.base * TITLE_LINE).max(theme.scale.icon.lg),
            meta: text.base * CHIP_LINE,
            preview: text.sm * PREVIEW_LINE * PREVIEW_LINES as f32,
            least_full: rem * NOTE_REMS,
            line: (text.base * FILE_LINE + px(FILE_PADDING)).max(rem * FILE_REMS),
        }
    }

    pub fn row(&self, shape: RowShape) -> Pixels {
        let below = [
            shape.has_meta().then_some(self.meta),
            shape.has_preview().then_some(self.preview),
        ];
        let below: Pixels = below
            .into_iter()
            .flatten()
            .map(|part| part + px(ROW_GAP))
            .sum();
        let height = self.title + below + px(2. * ROW_PADDING);
        match shape {
            RowShape::Full => height.max(self.least_full),
            RowShape::Line => self.line,
            RowShape::Text { .. } | RowShape::Meta => height,
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct Rows {
    pub items: Rc<NoteItems>,
    pub heights: RowHeights,
    pub visibility: FolioVisibility,
    pub sizes: Rc<Vec<Size<Pixels>>>,
}

impl Rows {
    pub fn new(
        items: Rc<NoteItems>,
        heights: RowHeights,
        visibility: FolioVisibility,
        source: &Source,
    ) -> Self {
        let rows = items
            .items
            .iter()
            .map(|item| heights.row(RowShape::of(item, source, &visibility)));
        let top = std::iter::once(px(LIST_TOP + ROW_MARGIN));
        let bottom = std::iter::once(px(LIST_BOTTOM - ROW_MARGIN));
        let sizes = top.chain(rows).chain(bottom);
        Self {
            sizes: Rc::new(sizes.map(|height| size(px(0.), height)).collect()),
            items,
            heights,
            visibility,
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

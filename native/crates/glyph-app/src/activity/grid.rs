use std::ops::Range;

use gpui::{Pixels, px};

pub(super) const GAP: f32 = 12.;
const CONTENT_WIDTH: f32 = 860.;
const FEED_BLEED: f32 = 40.;
const COMPACT_SIDE: f32 = 18.;
const COMPACT_WINDOW: f32 = 640.;
const NARROW_WINDOW: f32 = 900.;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Grid {
    pub content: Pixels,
    pub feed: Pixels,
    pub card: Pixels,
    pub columns: usize,
}

fn least_card(window: Pixels) -> f32 {
    match window.as_f32() {
        width if width <= COMPACT_WINDOW => 144.,
        width if width <= NARROW_WINDOW => 160.,
        _ => 184.,
    }
}

fn side_room(window: Pixels) -> Pixels {
    match window <= px(COMPACT_WINDOW) {
        true => px(COMPACT_SIDE),
        false => (window * 0.04).clamp(px(40.), px(56.)),
    }
}

pub fn content_width(pane: Pixels, window: Pixels) -> Pixels {
    (pane - side_room(window) * 2.).clamp(px(0.), px(CONTENT_WIDTH))
}

pub fn bottom_room(window: Pixels) -> Pixels {
    (window * 0.05).clamp(px(34.), px(64.))
}

impl Grid {
    pub fn fit(pane: Pixels, window: Pixels) -> Self {
        let bleed = match window <= px(COMPACT_WINDOW) {
            true => px(0.),
            false => px(FEED_BLEED),
        };
        let content = content_width(pane, window);
        let feed = content + bleed;
        let columns = ((feed + px(GAP)) / px(least_card(window) + GAP)).floor() as usize;
        let columns = columns.max(1);
        let card = (feed - px(GAP) * (columns - 1) as f32) / columns as f32;
        Self {
            content,
            feed,
            card: card.max(px(0.)),
            columns,
        }
    }

    pub fn rows(&self, notes: usize) -> usize {
        notes.div_ceil(self.columns.max(1))
    }

    pub fn row(&self, index: usize, notes: usize) -> Range<usize> {
        let start = (index * self.columns).min(notes);
        start..(start + self.columns).min(notes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_fill_the_feed_in_as_many_columns_as_fit() {
        let wide = Grid::fit(px(861.), px(1440.));
        assert_eq!((wide.content, wide.feed), (px(749.), px(789.)));
        assert_eq!(wide.columns, 4);
        assert_eq!(wide.card, px(188.25));
        assert_eq!(wide.rows(9), 3);
        assert_eq!(wide.row(2, 9), 8..9);
        let compact = Grid::fit(px(600.), px(600.));
        assert_eq!((compact.feed, compact.columns), (px(564.), 3));
        assert_eq!(Grid::fit(px(10.), px(600.)).columns, 1);
    }
}

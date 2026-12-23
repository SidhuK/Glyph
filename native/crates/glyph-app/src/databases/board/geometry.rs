use std::ops::Range;

use gpui::{Pixels, Point, point, px};

pub const INSET: f32 = 16.;
pub const LANE_WIDTH: f32 = 250.;
pub const COVER_HEIGHT: f32 = 132.;
pub const LANE_PITCH: f32 = 274.;
pub const TRAILING: f32 = 56.;
pub const BOARD_TOP: f32 = 4.;
pub const HEADER_HEIGHT: f32 = 40.;
pub const BODY_TOP: f32 = 4.;
pub const BODY_BOTTOM: f32 = 48.;
pub const CARD_GAP: f32 = 8.;
pub const ADD_HEIGHT: f32 = 32.;
pub const EMPTY_HEIGHT: f32 = 64.;
const OVERSCAN: f32 = 240.;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stack {
    tops: Vec<Pixels>,
    heights: Vec<Pixels>,
    end: Pixels,
}

impl Stack {
    pub fn new(heights: Vec<Pixels>) -> Self {
        let mut end = px(HEADER_HEIGHT + BODY_TOP);
        let tops = heights
            .iter()
            .map(|height| {
                let top = end;
                end += *height + px(CARD_GAP);
                top
            })
            .collect();
        if heights.is_empty() {
            end += px(EMPTY_HEIGHT + CARD_GAP);
        }
        Self { tops, heights, end }
    }

    pub fn top(&self, index: usize) -> Pixels {
        self.tops.get(index).copied().unwrap_or(self.end)
    }

    pub fn end(&self) -> Pixels {
        self.end
    }

    pub fn height(&self) -> Pixels {
        self.end + px(ADD_HEIGHT + BODY_BOTTOM)
    }

    pub fn visible(&self, scrolled: Pixels, available: Pixels) -> Range<usize> {
        let (from, to) = (
            scrolled - px(OVERSCAN + BOARD_TOP),
            scrolled + available + px(OVERSCAN),
        );
        let ends_before = |index: usize| self.tops[index] + self.heights[index] < from;
        let count = self.tops.len();
        let start = partition(count, ends_before);
        let end = partition(count, |index| self.tops[index] < to);
        start..end.max(start)
    }

    pub fn card_at(&self, offset: Pixels) -> Option<usize> {
        let index = partition(self.tops.len(), |index| {
            self.tops[index] + self.heights[index] < offset
        });
        (index < self.tops.len()).then_some(index)
    }
}

fn partition(count: usize, is_before: impl Fn(usize) -> bool) -> usize {
    let (mut low, mut high) = (0, count);
    while low < high {
        let middle = (low + high) / 2;
        match is_before(middle) {
            true => low = middle + 1,
            false => high = middle,
        }
    }
    low
}

pub fn lane_left(index: usize) -> Pixels {
    px(INSET + LANE_PITCH * index as f32)
}

pub fn board_width(lanes: usize) -> Pixels {
    let gap = LANE_PITCH - LANE_WIDTH;
    px(INSET + LANE_PITCH * lanes as f32 - gap + TRAILING)
}

pub fn visible_lanes(count: usize, scrolled: Pixels, available: Pixels) -> Range<usize> {
    let pitch = px(LANE_PITCH);
    let start = ((scrolled - px(INSET)) / pitch).floor().max(0.) as usize;
    let end = ((scrolled + available - px(INSET)) / pitch).ceil().max(0.) as usize;
    start.min(count)..end.min(count)
}

pub fn place_at(position: Point<Pixels>, lanes: &[&Stack]) -> Option<(usize, Option<usize>)> {
    let across = position.x - px(INSET);
    if across < px(0.) {
        return None;
    }
    let lane = (across / px(LANE_PITCH)).floor() as usize;
    let inside = across - px(LANE_PITCH) * lane as f32;
    let stack = lanes.get(lane).filter(|_| inside <= px(LANE_WIDTH))?;
    Some((lane, stack.card_at(position.y - px(BOARD_TOP))))
}

pub fn content_point(
    position: Point<Pixels>,
    origin: Point<Pixels>,
    scroll: Point<Pixels>,
) -> Point<Pixels> {
    point(
        position.x - origin.x - scroll.x,
        position.y - origin.y - scroll.y,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stack(count: usize) -> Stack {
        Stack::new(vec![px(42.); count])
    }

    #[test]
    fn only_cards_near_the_pane_are_drawn() {
        let cards = stack(1000);
        assert_eq!(cards.visible(px(0.), px(500.)).start, 0);
        let shown = cards.visible(px(25_000.), px(500.));
        assert!(shown.contains(&500) && shown.len() < 25, "{shown:?}");
        assert_eq!(cards.visible(px(90_000.), px(500.)), 1000..1000);
        assert_eq!(stack(0).visible(px(0.), px(500.)), 0..0);
    }

    #[test]
    fn a_drop_lands_before_the_card_under_the_pointer() {
        let (first, second) = (stack(3), stack(0));
        let lanes = [&first, &second];
        let at = |x: f32, y: f32| place_at(point(px(x), px(y)), &lanes);
        assert_eq!(at(100., 20.), Some((0, Some(0))));
        assert_eq!(at(100., 102.), Some((0, Some(1))));
        assert_eq!(at(100., 900.), Some((0, None)));
        assert_eq!(at(300., 60.), Some((1, None)));
        assert_eq!(at(280., 60.), None);
        assert_eq!(at(700., 60.), None);
        assert_eq!(at(4., 60.), None);
    }

    #[test]
    fn lanes_outside_the_pane_are_skipped() {
        assert_eq!(visible_lanes(7, px(0.), px(860.)), 0..4);
        assert_eq!(visible_lanes(7, px(300.), px(500.)), 1..3);
        assert_eq!(visible_lanes(2, px(0.), px(2000.)), 0..2);
    }
}

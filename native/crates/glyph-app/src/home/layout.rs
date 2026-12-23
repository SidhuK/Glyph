use glyph_core::home::{
    CardContent, CardLayout, HomeView, ShelfLayout, Spot, layout_cards, layout_shelf,
};

use super::{look::CardLook, scene::Scene};

pub(super) const TOP: f32 = 28.;
pub(super) const SIDE: f32 = 48.;
pub(super) const BOTTOM: f32 = 300.;
pub(super) const BOTTOM_WITHOUT_YEAR: f32 = 48.;
pub(super) const WIDEST: f32 = 1000.;
pub(super) const HEADING_HEIGHT: f32 = 46.;

const TALLEST_CARD: f32 = 240.;
const DRAG_STEP: f32 = 48.;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Layout {
    pub width: f32,
    pub look: CardLook,
    pub shelf: ShelfLayout,
    pub shelf_top: f32,
    pub heading_top: f32,
    pub cards_top: f32,
    pub cards: CardLayout,
}

fn has_heading(scene: &Scene) -> bool {
    scene.request.span.is_some()
        || scene.request.scope.name().is_some()
        || !scene.activity.folders.is_empty()
}

fn heading_above_shelf(view: &HomeView) -> f32 {
    match view.place {
        Some(_) => HEADING_HEIGHT,
        None => 0.,
    }
}

impl Layout {
    pub fn of(scene: &Scene, look: CardLook, width: f32) -> Self {
        let place = scene.view.place.as_deref();
        let cards = scene.cards.notes.iter().zip(&scene.cards.lengths);
        let contents: Vec<_> = cards
            .map(|(note, lengths)| CardContent {
                line_lengths: look.shows_preview.then_some(lengths),
                has_foot: look.has_foot(note, place),
            })
            .collect();
        let shelf = layout_shelf(scene.activity.folders.len(), width);
        let heading = f32::from(u8::from(has_heading(scene))) * HEADING_HEIGHT;
        let shelf_top = heading_above_shelf(&scene.view);
        let cards_top = shelf.height + heading;
        Self {
            width,
            look,
            heading_top: match scene.view.place {
                Some(_) => 0.,
                None => shelf.height,
            },
            shelf_top,
            cards_top,
            cards: layout_cards(&contents, width, cards_top),
            shelf,
        }
    }

    pub fn mouth(&self, scene: &Scene, folder: &str) -> Option<Spot> {
        let folders = &scene.activity.folders;
        let index = folders.iter().position(|known| known.path == folder)?;
        self.shelf.folder_mouth(index, self.shelf_top)
    }

    pub fn cards_within(&self, top: f32, bottom: f32) -> std::ops::Range<usize> {
        let spots = &self.cards.spots;
        let first = spots.partition_point(|spot| spot.y + TALLEST_CARD < top);
        let end = spots.partition_point(|spot| spot.y <= bottom);
        first..end.max(first)
    }

    fn columns(&self) -> usize {
        let spots = self.cards.spots.iter();
        spots.take_while(|spot| spot.y == self.cards_top).count()
    }

    pub fn is_stretched_from(&self, before: &Self) -> bool {
        self.columns() == before.columns() && (self.width - before.width).abs() < DRAG_STEP
    }

    pub fn height(&self, bottom: f32) -> f32 {
        let shelf = self.shelf_top + self.shelf.height;
        TOP + self.cards.height.max(shelf) + bottom
    }
}

pub(super) fn column_width(pane: f32) -> f32 {
    (pane - SIDE * 2.).clamp(0., WIDEST).floor()
}

#[cfg(test)]
mod tests {
    use glyph_core::home::CardSpot;

    use super::*;

    #[test]
    fn only_the_cards_near_the_view_are_drawn() {
        let spots = (0..100)
            .map(|index| CardSpot {
                x: 0.,
                y: index as f32 * 100.,
                height: 90.,
                is_cut: false,
                has_foot: true,
            })
            .collect();
        let cards = CardLayout {
            spots,
            card_width: 200.,
            height: 10_000.,
        };
        let layout = Layout {
            cards,
            ..Layout::default()
        };
        assert_eq!(layout.cards_within(0., 250.), 0..3);
        assert_eq!(layout.cards_within(5_000., 5_200.), 48..53);
        assert_eq!(layout.cards_within(20_000., 20_100.), 100..100);
    }
}

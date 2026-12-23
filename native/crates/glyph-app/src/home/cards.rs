use std::time::Instant;

use glyph_core::home::child_folder_of;
use gpui::{AnyElement, Context, IntoElement, SharedString, Window, div, prelude::*};

use super::{
    card::Card,
    dates::HomeDates,
    flight::{Pose, Timing},
    ghosts::{Leaving, card_in},
    layout::Layout,
    page::HomePage,
    scene::Scene,
};
use crate::ui::followed_focus;

const FLIGHT_REACH: f32 = 900.;
const OVERSCAN: f32 = 400.;
const LOAD_AHEAD: usize = 24;
const SETTLE_STEP: f32 = 0.014;
const LAST_STEP: usize = 12;
const FADE: f32 = 0.1;
const RISE: f32 = 14.;
const ALMOST: f32 = 0.97;

impl HomePage {
    fn entrance(&self, scene: &Scene, layout: &Layout, index: usize) -> Pose {
        let spot = &layout.cards.spots[index];
        let path = &scene.cards.notes[index].note_path;
        let mouth = (spot.y < FLIGHT_REACH)
            .then(|| {
                self.doors.entry.or_else(|| {
                    let folder = child_folder_of(path, scene.view.place.as_deref())?;
                    layout.mouth(scene, folder)
                })
            })
            .flatten();
        match mouth {
            Some(door) => card_in(door, spot, layout.cards.card_width),
            None => Pose {
                y: spot.y + RISE,
                scale: ALMOST,
                opacity: 0.,
                ..Pose::at(spot.x, spot.y)
            },
        }
    }

    fn want_details(&self, scene: &Scene, range: std::ops::Range<usize>, cx: &mut Context<Self>) {
        if scene.cards.has_more && range.end + LOAD_AHEAD >= scene.cards.notes.len() {
            self.read_more(cx);
        }
        if !self.layout.look.shows_tasks {
            return;
        }
        self.extras.update(cx, |extras, cx| {
            let notes = scene.cards.notes[range].iter();
            let notes = notes.filter(|note| note.is_markdown).map(|note| {
                let updated = note.updated.as_deref().unwrap_or_default();
                (note.note_path.as_str(), updated)
            });
            extras.want(notes, cx);
        });
    }

    pub(super) fn render_cards(
        &mut self,
        scene: &Scene,
        layout: &Layout,
        now: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let top = -f32::from(self.scroll.offset().y);
        let bottom = top + f32::from(self.size.height);
        let range = layout.cards_within(top - OVERSCAN, bottom + OVERSCAN);
        self.want_details(scene, range.clone(), cx);
        let dates = HomeDates::new(cx);
        let mut cards = Vec::with_capacity(range.len());
        for index in range.clone() {
            let note = &scene.cards.notes[index];
            let spot = layout.cards.spots[index];
            let place = Pose::at(spot.x, spot.y);
            if self.is_flying && !self.card_moves.knows(&note.note_path) && !cx.reduce_motion() {
                let delay = index.min(LAST_STEP) as f32 * SETTLE_STEP;
                let timing = Timing {
                    delay,
                    fade_delay: delay,
                    fade: FADE,
                };
                let from = self.entrance(scene, layout, index);
                self.card_moves
                    .enter(&note.note_path, from, place, timing, now);
            }
            let card = Card {
                note,
                spot,
                width: layout.cards.card_width,
                pose: self.card_moves.settle(&note.note_path, place, FADE, now),
            };
            let path = note.note_path.clone();
            let id = SharedString::from(format!("card-focus-{path}"));
            let focus = followed_focus(id, window, cx, move |page, _, cx| {
                page.show_card(&path, cx);
            });
            let focus = focus.tab_index(1).tab_stop(true);
            cards.push(self.render_open_card(&card, &focus, dates, cx));
        }
        let shown = scene.cards.notes[range].iter();
        self.card_moves
            .keep(shown.map(|note| note.note_path.as_str()));
        cards
    }

    pub(super) fn render_leaving_cards(
        &self,
        now: Instant,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let dates = HomeDates::new(cx);
        let cards = self.ghosts.iter().filter_map(|ghost| match &ghost.what {
            Leaving::Card { note, spot, width } => {
                let card = Card {
                    note,
                    spot: *spot,
                    width: *width,
                    pose: ghost.motion.pose(now),
                };
                Some(self.render_card(&card, dates, cx).into_any_element())
            }
            Leaving::Folder { .. } => None,
        });
        div()
            .id("leaving-cards")
            .children(cards.collect::<Vec<_>>())
    }
}

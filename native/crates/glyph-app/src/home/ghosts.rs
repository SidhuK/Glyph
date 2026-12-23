use std::{collections::HashSet, sync::Arc, time::Instant};

use glyph_core::{
    folio::FolioItem,
    home::{CardSpot, FOLDER_HEIGHT, FOLDER_PEEK, FOLDER_WIDTH, HomeFolder, Spot, is_inside},
};

use super::{
    flight::{Move, Pose, Timing},
    layout::Layout,
    page::HomePage,
    scene::{Cards, Scene},
};

const AWAY: f32 = 0.94;
const IN_A_FOLDER: f32 = 0.4;
const IN_A_MOUTH: f32 = 0.3;

const FOLDER_LEAVES: Timing = Timing {
    delay: 0.,
    fade_delay: 0.,
    fade: 0.14,
};
const CARD_FADES: Timing = Timing {
    delay: 0.,
    fade_delay: 0.,
    fade: 0.12,
};
const CARD_RETURNS: Timing = Timing {
    fade_delay: 0.1,
    ..CARD_FADES
};

pub(super) enum Leaving {
    Card {
        note: Arc<FolioItem>,
        spot: CardSpot,
        width: f32,
    },
    Folder {
        folder: HomeFolder,
        cards: Arc<Cards>,
        count: usize,
        scale: f32,
    },
}

pub(super) struct Ghost {
    pub what: Leaving,
    pub motion: Move,
}

pub(super) fn folder_away(at: Pose, door: Option<Spot>, scale: f32) -> Pose {
    match door {
        Some(door) => Pose {
            x: door.x - FOLDER_WIDTH * scale / 2.,
            y: door.y - (FOLDER_PEEK + FOLDER_HEIGHT / 2.) * scale,
            scale: IN_A_FOLDER,
            opacity: 0.,
        },
        None => Pose {
            scale: AWAY,
            opacity: 0.,
            ..at
        },
    }
}

pub(super) fn card_in(door: Spot, spot: &CardSpot, width: f32) -> Pose {
    Pose {
        x: door.x - width / 2.,
        y: door.y - spot.height / 2.,
        scale: IN_A_MOUTH,
        opacity: 0.,
    }
}

impl HomePage {
    fn leaving_folders(&mut self, previous: &Scene, before: &Layout, next: &Scene, now: Instant) {
        let kept: HashSet<&str> = next
            .activity
            .folders
            .iter()
            .map(|folder| folder.path.as_str())
            .collect();
        for folder in &previous.activity.folders {
            if kept.contains(folder.path.as_str()) {
                continue;
            }
            let Some(pose) = self.folder_moves.pose(&folder.path, now) else {
                continue;
            };
            let scale = before.shelf.scale;
            let away = folder_away(pose, self.doors.exit, scale);
            let counts = &previous.activity.folder_counts;
            self.ghosts.push(Ghost {
                what: Leaving::Folder {
                    folder: folder.clone(),
                    cards: previous.cards.clone(),
                    count: counts.get(&folder.path).copied().unwrap_or(0),
                    scale,
                },
                motion: Move::new(pose, away, FOLDER_LEAVES, now),
            });
        }
    }

    fn leaving_cards(&mut self, previous: &Scene, before: &Layout, next: &Scene, now: Instant) {
        let notes = next.cards.notes.iter();
        let kept: HashSet<&str> = notes.map(|note| note.note_path.as_str()).collect();
        for (note, spot) in previous.cards.notes.iter().zip(&before.cards.spots) {
            let path = note.note_path.as_str();
            let Some(pose) = self.card_moves.pose(path, now) else {
                continue;
            };
            if kept.contains(path) {
                continue;
            }
            let width = before.cards.card_width;
            let returns = is_inside(path, previous.view.place.as_deref());
            let (away, timing) = match self.doors.exit.filter(|_| returns) {
                Some(door) => (card_in(door, spot, width), CARD_RETURNS),
                None => (
                    Pose {
                        opacity: 0.,
                        ..pose
                    },
                    CARD_FADES,
                ),
            };
            self.ghosts.push(Ghost {
                what: Leaving::Card {
                    note: note.clone(),
                    spot: *spot,
                    width,
                },
                motion: Move::new(pose, away, timing, now),
            });
        }
    }

    pub(super) fn leave_behind(
        &mut self,
        previous: &Scene,
        before: &Layout,
        next: &Scene,
        is_new_view: bool,
    ) {
        let now = self.clock.now();
        self.leaving_folders(previous, before, next, now);
        if is_new_view {
            self.leaving_cards(previous, before, next, now);
        }
    }
}

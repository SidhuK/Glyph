use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use glyph_core::home::{Spot, child_folder_of};

const STIFFNESS: f32 = 330.;
const DAMPING: f32 = 34.;
const SETTLED_SECONDS: f32 = 0.6;
const LONGEST_FRAME: Duration = Duration::from_millis(40);
const LONGEST_SLOW_FRAME: Duration = Duration::from_millis(100);

pub(super) struct FrameClock {
    shown: Instant,
    ticked: Instant,
    is_slow: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pose {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub opacity: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Timing {
    pub delay: f32,
    pub fade_delay: f32,
    pub fade: f32,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Move {
    from: Pose,
    to: Pose,
    start: Instant,
    timing: Timing,
}

#[derive(Default)]
pub(super) struct Moves(HashMap<String, Move>);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Doors {
    pub entry: Option<Spot>,
    pub exit: Option<Spot>,
}

impl Default for FrameClock {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            shown: now,
            ticked: now,
            is_slow: false,
        }
    }
}

impl FrameClock {
    pub fn now(&self) -> Instant {
        self.shown
    }

    pub fn tick(&mut self, now: Instant) -> Instant {
        let elapsed = now.saturating_duration_since(self.ticked);
        let longest = match self.is_slow {
            true => LONGEST_SLOW_FRAME,
            false => LONGEST_FRAME,
        };
        self.shown += elapsed.min(longest);
        self.is_slow = elapsed > LONGEST_FRAME;
        self.ticked = now;
        self.shown
    }
}

impl Pose {
    pub fn at(x: f32, y: f32) -> Self {
        Self {
            x,
            y,
            scale: 1.,
            opacity: 1.,
        }
    }

    fn between(self, to: Self, travel: f32, fade: f32) -> Self {
        let mix = |from: f32, to: f32, share: f32| from + (to - from) * share;
        Self {
            x: mix(self.x, to.x, travel),
            y: mix(self.y, to.y, travel),
            scale: mix(self.scale, to.scale, travel),
            opacity: mix(self.opacity, to.opacity, fade),
        }
    }
}

pub(super) fn spring(seconds: f32) -> f32 {
    if seconds <= 0. {
        return 0.;
    }
    if seconds >= SETTLED_SECONDS {
        return 1.;
    }
    let decay = DAMPING / 2.;
    let swing = (STIFFNESS - decay * decay).sqrt();
    let angle = swing * seconds;
    1. - (-decay * seconds).exp() * (angle.cos() + decay / swing * angle.sin())
}

impl Move {
    pub fn new(from: Pose, to: Pose, timing: Timing, start: Instant) -> Self {
        Self {
            from,
            to,
            start,
            timing,
        }
    }

    fn seconds(&self, now: Instant) -> f32 {
        now.saturating_duration_since(self.start).as_secs_f32()
    }

    pub fn pose(&self, now: Instant) -> Pose {
        let seconds = self.seconds(now);
        let faded = (seconds - self.timing.fade_delay) / self.timing.fade.max(f32::EPSILON);
        let travel = spring(seconds - self.timing.delay);
        self.from.between(self.to, travel, faded.clamp(0., 1.))
    }

    pub fn is_over(&self, now: Instant) -> bool {
        self.seconds(now) >= SETTLED_SECONDS + self.timing.delay
    }

    pub fn is_faded(&self, now: Instant) -> bool {
        self.seconds(now) >= self.timing.fade_delay + self.timing.fade
    }
}

impl Moves {
    pub fn knows(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }

    pub fn enter(&mut self, key: &str, from: Pose, to: Pose, timing: Timing, now: Instant) {
        let entrance = Move::new(from, to, timing, now);
        self.0.insert(key.to_owned(), entrance);
    }

    pub fn settle(&mut self, key: &str, to: Pose, fade: f32, now: Instant) -> Pose {
        let timing = Timing {
            fade,
            ..Timing::default()
        };
        match self.0.get_mut(key) {
            None => {
                let mut settled = Move::new(to, to, timing, now);
                settled.timing.fade = 0.;
                self.0.insert(key.to_owned(), settled);
                to
            }
            Some(known) if known.to == to => known.pose(now),
            Some(known) => {
                *known = Move::new(known.pose(now), to, timing, now);
                known.pose(now)
            }
        }
    }

    pub fn stretch(&mut self, key: &str, to: Pose) {
        if let Some(known) = self.0.get_mut(key) {
            known.to = Pose {
                opacity: known.to.opacity,
                ..to
            };
        }
    }

    pub fn pose(&self, key: &str, now: Instant) -> Option<Pose> {
        self.0.get(key).map(|known| known.pose(now))
    }

    pub fn is_moving(&self, now: Instant) -> bool {
        let mut moves = self.0.values();
        moves.any(|known| known.from != known.to && !known.is_over(now))
    }

    pub fn keep<'a>(&mut self, keys: impl Iterator<Item = &'a str>) {
        let mut rest = std::mem::take(&mut self.0);
        self.0.extend(keys.filter_map(|key| rest.remove_entry(key)));
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

fn door_to(
    inner: Option<&str>,
    outer: Option<&str>,
    mouth: impl Fn(&str) -> Option<Spot>,
) -> Option<Spot> {
    let inside = format!("{}/", inner?);
    mouth(child_folder_of(&inside, outer)?)
}

impl Doors {
    pub fn between(
        previous: Option<&str>,
        place: Option<&str>,
        previous_mouth: impl Fn(&str) -> Option<Spot>,
        mouth: impl Fn(&str) -> Option<Spot>,
    ) -> Self {
        if previous == place {
            return Self::default();
        }
        Self {
            entry: door_to(place, previous, previous_mouth),
            exit: door_to(previous, place, mouth),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_frame_does_not_skip_a_flight() {
        let mut clock = FrameClock::default();
        let start = clock.now();
        clock.tick(start + Duration::from_secs(3));
        assert_eq!(clock.now(), start + LONGEST_FRAME);
        clock.tick(start + Duration::from_millis(3016));
        assert_eq!(clock.now(), start + Duration::from_millis(56));
    }

    #[test]
    fn a_slow_machine_shows_fewer_frames_but_not_a_slower_flight() {
        let mut clock = FrameClock::default();
        let start = clock.now();
        for frame in 1..=4 {
            clock.tick(start + Duration::from_millis(80) * frame);
        }
        assert_eq!(clock.now(), start + Duration::from_millis(280));
    }

    #[test]
    fn a_spring_leaves_slowly_and_arrives() {
        assert_eq!(spring(0.), 0.);
        assert!(spring(0.02) < 0.1);
        assert!((spring(0.4) - 1.).abs() < 0.01);
        assert_eq!(spring(2.), 1.);
    }

    #[test]
    fn a_card_turns_around_from_where_it_is() {
        let start = Instant::now();
        let mut moves = Moves::default();
        moves.settle("a", Pose::at(0., 0.), 0.1, start);
        moves.settle("a", Pose::at(100., 0.), 0.1, start);
        let middle = start + Duration::from_millis(100);
        let reached = moves.pose("a", middle).unwrap();
        assert!(reached.x > 0. && reached.x < 100.);
        assert_eq!(moves.settle("a", Pose::at(0., 0.), 0.1, middle), reached);
        assert!(moves.is_moving(middle));
        assert!(!moves.is_moving(middle + Duration::from_secs(1)));
    }

    #[test]
    fn a_card_that_arrived_follows_a_drag_at_once() {
        let start = Instant::now();
        let mut moves = Moves::default();
        moves.settle("a", Pose::at(0., 0.), 0.1, start);
        let later = start + Duration::from_secs(1);
        moves.stretch("a", Pose::at(9., 0.));
        assert_eq!(moves.settle("a", Pose::at(9., 0.), 0.1, later).x, 9.);
    }

    #[test]
    fn notes_come_out_of_the_folder_that_was_opened() {
        let mouth = |at: f32| {
            move |folder: &str| {
                (folder == "Work" || folder == "Work/Deep").then_some(Spot { x: at, y: 0. })
            }
        };
        let into = Doors::between(None, Some("Work"), mouth(1.), mouth(2.));
        assert_eq!((into.entry.map(|door| door.x), into.exit), (Some(1.), None));
        let back = Doors::between(Some("Work/Deep"), Some("Work"), mouth(1.), mouth(2.));
        assert_eq!((back.entry, back.exit.map(|door| door.x)), (None, Some(2.)));
        assert_eq!(
            Doors::between(None, None, mouth(1.), mouth(2.)),
            Doors::default()
        );
    }
}

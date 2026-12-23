use std::time::{Duration, Instant};

use gpui::{Pixels, Point, Size};

use super::projection::{Frame, Projection, View};

const BUTTON_ZOOM: f32 = 1.5;
const BUTTON_MOVE: Duration = Duration::from_millis(220);
const WHEEL_MOVE: Duration = Duration::from_millis(250);
const WHEEL_REST: Duration = Duration::from_millis(50);
const DOUBLE_CLICK_ZOOM: f32 = 2.2;
const DOUBLE_CLICK_MOVE: Duration = Duration::from_millis(200);
const INERTIA_MOVE: Duration = Duration::from_millis(200);
const INERTIA: f32 = 3.;
const FITTED: View = View {
    x: 0.5,
    y: 0.5,
    ratio: 1.,
};

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub nearest: f32,
    pub farthest: f32,
    pub padding: f32,
    pub wheel: f32,
}

#[derive(Clone, Copy, Debug)]
enum Easing {
    InOut,
    Out,
}

#[derive(Clone, Copy, Debug)]
struct Flight {
    from: View,
    to: View,
    start: Instant,
    duration: Duration,
    easing: Easing,
}

#[derive(Debug)]
pub struct Camera {
    view: View,
    previous: View,
    limits: Limits,
    flight: Option<Flight>,
    last_wheel: Option<(bool, Instant)>,
}

impl Easing {
    fn at(self, share: f32) -> f32 {
        match self {
            Self::Out => share * (2. - share),
            Self::InOut if share < 0.5 => 2. * share * share,
            Self::InOut => -1. + (4. - 2. * share) * share,
        }
    }
}

impl Camera {
    pub fn new(limits: Limits) -> Self {
        Self {
            view: FITTED,
            previous: FITTED,
            limits,
            flight: None,
            last_wheel: None,
        }
    }

    pub fn ratio(&self) -> f32 {
        self.view.ratio
    }

    pub fn percent(&self) -> u32 {
        (100. / self.view.ratio).round() as u32
    }

    pub fn is_flying(&self) -> bool {
        self.flight.is_some()
    }

    pub fn project(&self, frame: Frame, area: Size<f32>) -> Projection {
        Projection::new(frame, self.view, area, self.limits.padding)
    }

    pub fn fitted(&self, frame: Frame, area: Size<f32>) -> Projection {
        Projection::new(frame, FITTED, area, self.limits.padding)
    }

    fn bounded(&self, ratio: f32) -> f32 {
        ratio.clamp(self.limits.nearest, self.limits.farthest)
    }

    fn fly(&mut self, to: View, duration: Duration, easing: Easing, now: Instant) {
        let from = self.view;
        self.flight = (from != to).then_some(Flight {
            from,
            to,
            start: now,
            duration,
            easing,
        });
    }

    pub fn advance(&mut self, now: Instant) -> bool {
        let Some(flight) = self.flight else {
            return false;
        };
        let elapsed = now.saturating_duration_since(flight.start).as_secs_f32();
        let share = (elapsed / flight.duration.as_secs_f32()).min(1.);
        let mix = |from: f32, to: f32| from + (to - from) * flight.easing.at(share);
        self.move_to(View {
            x: mix(flight.from.x, flight.to.x),
            y: mix(flight.from.y, flight.to.y),
            ratio: mix(flight.from.ratio, flight.to.ratio),
        });
        if share >= 1. {
            self.view = flight.to;
            self.flight = None;
        }
        true
    }

    fn move_to(&mut self, view: View) {
        self.previous = std::mem::replace(&mut self.view, view);
    }

    pub fn land(&mut self) {
        if let Some(flight) = self.flight.take() {
            self.move_to(flight.to);
        }
    }

    pub fn zoom_step(&mut self, closer: bool, now: Instant) {
        let factor = if closer {
            1. / BUTTON_ZOOM
        } else {
            BUTTON_ZOOM
        };
        let to = View {
            ratio: self.bounded(self.view.ratio * factor),
            ..self.view
        };
        self.fly(to, BUTTON_MOVE, Easing::InOut, now);
    }

    pub fn fit(&mut self, now: Instant) {
        self.fly(FITTED, BUTTON_MOVE, Easing::InOut, now);
    }

    fn towards(&self, projection: &Projection, at: Point<f32>, ratio: f32) -> View {
        let ratio = self.bounded(ratio);
        let kept = 1. - ratio / self.view.ratio;
        let target = projection.framed_at(at);
        View {
            x: self.view.x + (target.x - self.view.x) * kept,
            y: self.view.y + (target.y - self.view.y) * kept,
            ratio,
        }
    }

    pub fn wheel(&mut self, projection: &Projection, at: Point<f32>, closer: bool, now: Instant) {
        let factor = match closer {
            true => 1. / self.limits.wheel,
            false => self.limits.wheel,
        };
        let to = self.towards(projection, at, self.view.ratio * factor);
        if to.ratio == self.view.ratio {
            return;
        }
        let is_early = self.last_wheel.is_some_and(|(direction, last)| {
            direction == closer && now.saturating_duration_since(last) < WHEEL_REST
        });
        if is_early {
            return;
        }
        self.last_wheel = Some((closer, now));
        self.fly(to, WHEEL_MOVE, Easing::Out, now);
    }

    pub fn double_click(&mut self, projection: &Projection, at: Point<f32>, now: Instant) {
        let to = self.towards(projection, at, self.view.ratio / DOUBLE_CLICK_ZOOM);
        self.fly(to, DOUBLE_CLICK_MOVE, Easing::InOut, now);
    }

    pub fn pan(&mut self, projection: &Projection, from: Point<Pixels>, to: Point<Pixels>) {
        self.flight = None;
        let moved = (to - from).map(f32::from);
        self.move_to(View {
            x: self.view.x - moved.x / projection.unit,
            y: self.view.y + moved.y / projection.unit,
            ratio: self.view.ratio,
        });
    }

    pub fn coast(&mut self, now: Instant) {
        let to = View {
            x: self.view.x + INERTIA * (self.view.x - self.previous.x),
            y: self.view.y + INERTIA * (self.view.y - self.previous.y),
            ratio: self.view.ratio,
        };
        self.fly(to, INERTIA_MOVE, Easing::Out, now);
    }
}

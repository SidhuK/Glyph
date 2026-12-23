use std::time::{Duration, Instant};

const CONTENT_OUT: Duration = Duration::from_millis(180);
const CHECK_IN: Duration = Duration::from_millis(80);
const CHECK_DRAW: Duration = Duration::from_millis(200);
const CRUMB_PULSE: Duration = Duration::from_millis(520);
const HOLD: Duration = Duration::from_millis(320);
const WINDOW_OUT: Duration = Duration::from_millis(160);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TuckFrame {
    pub content: f32,
    pub check: f32,
    pub drawn: f32,
    pub crumb: f32,
    pub window: f32,
}

impl TuckFrame {
    pub const REST: Self = Self {
        content: 1.,
        check: 0.,
        drawn: 0.,
        crumb: 0.,
        window: 1.,
    };

    pub fn at(elapsed: Duration) -> Self {
        let progress = |start: Duration, length: Duration| {
            let passed = elapsed.saturating_sub(start);
            (passed.as_secs_f32() / length.as_secs_f32()).min(1.)
        };
        let ease_out = |value: f32| 1. - (1. - value).powi(2);
        let pulse = progress(CONTENT_OUT, CRUMB_PULSE);
        let leaving = progress(CONTENT_OUT + CHECK_DRAW + HOLD, WINDOW_OUT);
        Self {
            content: 1. - ease_out(progress(Duration::ZERO, CONTENT_OUT)),
            check: progress(CONTENT_OUT, CHECK_IN),
            drawn: ease_out(progress(CONTENT_OUT, CHECK_DRAW)),
            crumb: (pulse / 0.3).min((1. - pulse) / 0.3).clamp(0., 1.),
            window: 1. - leaving * leaving,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Tuck(Instant);

impl Tuck {
    pub const LENGTH: Duration = Duration::from_millis(860);

    pub fn start() -> Self {
        Self(Instant::now())
    }

    pub fn frame(self) -> TuckFrame {
        TuckFrame::at(self.0.elapsed())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_leaves_before_the_check_and_the_window_last() {
        let at = |millis| TuckFrame::at(Duration::from_millis(millis));
        assert_eq!(at(0), TuckFrame::REST);
        assert_eq!((at(180).content, at(180).drawn), (0., 0.));
        assert_eq!((at(380).drawn, at(700).window), (1., 1.));
        assert_eq!(at(Tuck::LENGTH.as_millis() as u64).window, 0.);
    }
}

use std::time::Duration;

use gpui::Animation;
use gpui_base::Spring;

pub const FAST: Duration = Duration::from_millis(100);
pub const BASE: Duration = Duration::from_millis(150);
pub const PANEL: Duration = Duration::from_millis(180);
pub const PANE_SLIDE: Duration = Duration::from_millis(220);
pub const SPRING_SMOOTH: Duration = Duration::from_millis(250);
pub const SPRING_SNAPPY: Duration = Duration::from_millis(300);
pub const SPRING_BOUNCY: Duration = Duration::from_millis(450);
pub const TAB_LIT: Duration = Duration::from_millis(200);
pub const DIALOG: Duration = Duration::from_millis(200);
pub const UNFOLD: Duration = Duration::from_millis(350);
pub const MENU_IN: Duration = Duration::from_millis(120);
pub const MENU_OUT: Duration = Duration::from_millis(80);

pub const GENTLE: Spring = Spring::new(Duration::from_millis(363)).with_damping(0.722);
pub const BOUNCY: Spring = Spring::new(Duration::from_millis(314)).with_damping(0.425);
pub const SNAPPY: Spring = Spring::new(Duration::from_millis(281)).with_damping(0.671);
pub const POP: Spring = Spring::new(Duration::from_millis(314)).with_damping(0.725);
pub const WELCOME: Spring = Spring::new(Duration::from_millis(390)).with_damping(0.744);
pub const ACTIVITY: Spring = Spring::new(Duration::from_millis(341)).with_damping(0.732);
pub const UPDATE: Spring = Spring::new(Duration::from_millis(307)).with_damping(0.781);
pub const CHIP_IN: Spring = Spring::new(Duration::from_millis(260)).with_damping(0.85);
pub const GLIDE: Spring = Spring::new(Duration::from_millis(281)).with_damping(0.894);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curve {
    Linear,
    Standard,
    Ease,
    EaseIn,
    EaseOut,
    Soft,
    Drawer,
    Morph,
    OutQuint,
    InOutStrong,
    SpringSmooth,
    SpringSnappy,
    SpringBouncy,
}

impl Curve {
    pub fn sample(self, progress: f32) -> f32 {
        match self {
            Self::Linear => progress.clamp(0., 1.),
            Self::Standard => cubic_bezier(0.4, 0., 0.2, 1.)(progress),
            Self::Ease => cubic_bezier(0.25, 0.1, 0.25, 1.)(progress),
            Self::EaseIn => cubic_bezier(0.42, 0., 1., 1.)(progress),
            Self::EaseOut => cubic_bezier(0., 0., 0.58, 1.)(progress),
            Self::Soft => cubic_bezier(0.215, 0.61, 0.355, 1.)(progress),
            Self::Drawer => cubic_bezier(0.32, 0.72, 0., 1.)(progress),
            Self::Morph => cubic_bezier(0.19, 1., 0.22, 1.)(progress),
            Self::OutQuint => cubic_bezier(0.22, 1., 0.36, 1.)(progress),
            Self::InOutStrong => cubic_bezier(0.65, 0., 0.35, 1.)(progress),
            Self::SpringSmooth => sample_stops(SMOOTH_STOPS, progress),
            Self::SpringSnappy => sample_stops(SNAPPY_STOPS, progress),
            Self::SpringBouncy => sample_stops(BOUNCY_STOPS, progress),
        }
    }

    pub fn animation(self, duration: Duration) -> Animation {
        Animation::new(duration).with_easing(move |progress| self.sample(progress).clamp(0., 1.))
    }
}

fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32) -> impl Fn(f32) -> f32 {
    let axis = |first: f32, second: f32, t: f32| {
        let rest = 1. - t;
        3. * rest * rest * t * first + 3. * rest * t * t * second + t * t * t
    };
    move |progress| {
        let (mut low, mut high) = (0., 1.);
        for _ in 0..BEZIER_STEPS {
            let middle = (low + high) / 2.;
            if axis(x1, x2, middle) < progress {
                low = middle;
            } else {
                high = middle;
            }
        }
        axis(y1, y2, (low + high) / 2.)
    }
}

const BEZIER_STEPS: usize = 16;
const SMOOTH_STOPS: &[f32] = &[
    0., 0.054, 0.17, 0.305, 0.435, 0.552, 0.65, 0.731, 0.795, 0.845, 0.884, 0.913, 0.936, 0.953,
    0.965, 0.975, 0.981, 0.986, 0.99, 0.993, 1.,
];
const SNAPPY_STOPS: &[f32] = &[
    0., 0.034, 0.117, 0.223, 0.336, 0.447, 0.55, 0.64, 0.718, 0.783, 0.837, 0.879, 0.913, 0.939,
    0.958, 0.973, 0.983, 0.991, 0.996, 0.999, 1.001, 1.003, 1.003, 1.003, 1.,
];
const BOUNCY_STOPS: &[f32] = &[
    0., 0.035, 0.126, 0.252, 0.397, 0.545, 0.687, 0.814, 0.922, 1.007, 1.071, 1.114, 1.139, 1.148,
    1.145, 1.133, 1.115, 1.094, 1.072, 1.051, 1.031, 1.015, 1.001, 0.991, 0.984, 0.98, 0.978,
    0.978, 1.,
];

fn sample_stops(stops: &[f32], progress: f32) -> f32 {
    let last = stops.len() - 1;
    let position = progress.clamp(0., 1.) * last as f32;
    let index = (position as usize).min(last - 1);
    let fraction = position - index as f32;
    stops[index] + (stops[index + 1] - stops[index]) * fraction
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_start_at_zero_and_end_at_one() {
        for curve in [
            Curve::Linear,
            Curve::Standard,
            Curve::Ease,
            Curve::EaseIn,
            Curve::EaseOut,
            Curve::Drawer,
            Curve::Morph,
            Curve::OutQuint,
            Curve::InOutStrong,
            Curve::SpringSmooth,
            Curve::SpringSnappy,
            Curve::SpringBouncy,
        ] {
            assert!(curve.sample(0.).abs() < 0.001, "{curve:?}");
            assert!((curve.sample(1.) - 1.).abs() < 0.001, "{curve:?}");
        }
        assert!(Curve::SpringBouncy.sample(0.5) > 1.);
    }
}

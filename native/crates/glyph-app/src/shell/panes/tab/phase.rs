use std::time::Duration;

use crate::theme::motion::{Curve, SPRING_SMOOTH};

pub(in crate::shell::panes) const ENTER: Duration = SPRING_SMOOTH;
pub(in crate::shell::panes) const LEAVE: Duration = Duration::from_millis(270);
pub(in crate::shell::panes) const PLAIN_LEAVE: Duration = Duration::from_millis(120);
const PILL_IN: Duration = Duration::from_millis(120);
const LABEL_IN: Duration = Duration::from_millis(160);
const LABEL_DELAY: Duration = Duration::from_millis(40);
const CONTENT_OUT: Duration = Duration::from_millis(90);
const PILL_OUT: Duration = Duration::from_millis(180);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::shell::panes) enum Phase {
    Still,
    Entering(Duration),
    Leaving(Duration),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Look {
    pub width: f32,
    pub pill: f32,
    pub label: f32,
}

fn along(elapsed: Duration, delay: Duration, whole: Duration, curve: Curve) -> f32 {
    let passed = elapsed.saturating_sub(delay);
    if passed.is_zero() {
        return 0.;
    }
    if passed >= whole {
        return 1.;
    }
    curve.sample(passed.as_secs_f32() / whole.as_secs_f32())
}

impl Phase {
    pub(super) fn look(self, is_reduced: bool) -> Look {
        let full = Look {
            width: 1.,
            pill: 1.,
            label: 1.,
        };
        let none = Duration::ZERO;
        match self {
            Self::Leaving(elapsed) if is_reduced => {
                let left = 1. - along(elapsed, none, PLAIN_LEAVE, Curve::Ease);
                Look {
                    pill: left,
                    label: left,
                    ..full
                }
            }
            Self::Entering(elapsed) if !is_reduced => Look {
                width: along(elapsed, none, ENTER, Curve::SpringSmooth),
                pill: along(elapsed, none, PILL_IN, Curve::EaseOut),
                label: along(elapsed, LABEL_DELAY, LABEL_IN, Curve::EaseOut),
            },
            Self::Leaving(elapsed) => Look {
                width: 1. - along(elapsed, CONTENT_OUT, PILL_OUT, Curve::Drawer),
                pill: 1. - along(elapsed, CONTENT_OUT, PILL_OUT, Curve::EaseIn),
                label: 1. - along(elapsed, none, CONTENT_OUT, Curve::EaseOut),
            },
            Self::Still | Self::Entering(_) => full,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_grows_from_nothing_and_shrinks_back_to_it() {
        let start = Phase::Entering(Duration::ZERO).look(false);
        assert_eq!((start.width, start.label), (0., 0.));
        assert_eq!(Phase::Entering(ENTER).look(false), Phase::Still.look(false));
        assert_eq!(
            Phase::Leaving(Duration::ZERO).look(false),
            Phase::Still.look(false)
        );
        let end = Phase::Leaving(LEAVE).look(false);
        assert_eq!((end.width, end.pill, end.label), (0., 0., 0.));
    }

    #[test]
    fn without_motion_a_tab_appears_at_once_and_only_fades_away() {
        assert_eq!(
            Phase::Entering(Duration::ZERO).look(true),
            Phase::Still.look(true)
        );
        let end = Phase::Leaving(PLAIN_LEAVE).look(true);
        assert_eq!((end.width, end.label), (1., 0.));
    }
}

use std::{
    ops::Range,
    time::{Duration, Instant},
};

use gpui::Hsla;
use markraft_gpui::{LineLook, Span, SpanLook, TextLook};

use crate::theme::{color::mix, motion::Curve};

const DELAY: Duration = Duration::from_millis(80);
const DRAW: Duration = Duration::from_millis(240);
const LIFT: Duration = Duration::from_millis(140);

#[derive(Clone, Copy, Debug)]
pub struct Ink {
    pub before: usize,
    pub closes: bool,
    since: Instant,
    now: Instant,
}

#[derive(Clone, Copy)]
pub(super) struct InkColors {
    pub open: Hsla,
    pub closed: Hsla,
    pub strike: Hsla,
}

impl Ink {
    pub fn new(before: usize, closes: bool, now: Instant) -> Self {
        Self {
            before,
            closes,
            since: now,
            now,
        }
    }

    pub fn step(&mut self, now: Instant) {
        self.now = now;
    }

    pub fn is_dry(&self) -> bool {
        let whole = if self.closes { DELAY + DRAW } else { LIFT };
        self.now.saturating_duration_since(self.since) >= whole
    }

    fn progress(&self, curve: Curve) -> f32 {
        let elapsed = self.now.saturating_duration_since(self.since);
        let (delay, duration) = match self.closes {
            true => (DELAY, DRAW),
            false => (Duration::ZERO, LIFT),
        };
        let elapsed = elapsed.saturating_sub(delay).as_secs_f32();
        curve.sample((elapsed / duration.as_secs_f32()).min(1.))
    }

    pub(super) fn tint(&self, look: &mut LineLook, colors: InkColors) {
        let share = 100. * self.progress(Curve::Ease);
        let (from, to) = match self.closes {
            true => (colors.open, colors.closed),
            false => (colors.closed, colors.open),
        };
        look.text.color = Some(mix(to, share, from));
        look.text.strike = (!self.closes).then(|| colors.strike.opacity(1. - share / 100.));
    }

    pub(super) fn draw(&self, spans: Vec<Span>, length: usize, strike: Hsla) -> Vec<Span> {
        if !self.closes {
            return spans;
        }
        let drawn = (self.progress(Curve::OutQuint) * length as f32).round() as usize;
        let mut struck = Vec::with_capacity(spans.len() + 2);
        let mut at = 0;
        for mut span in spans {
            struck.extend(line_over(at..span.range.start.min(drawn), strike));
            at = at.max(span.range.end);
            if let SpanLook::Text { text, .. } = &mut span.look
                && span.range.end <= drawn
            {
                text.strike = Some(strike);
            }
            struck.push(span);
        }
        struck.extend(line_over(at..drawn, strike));
        struck
    }
}

fn line_over(range: Range<usize>, strike: Hsla) -> Option<Span> {
    let text = TextLook {
        strike: Some(strike),
        ..TextLook::default()
    };
    (range.start < range.end).then_some(Span {
        range,
        look: SpanLook::Text {
            text,
            fill: None,
            underline: None,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(closes: bool, elapsed: Duration) -> Ink {
        let start = Instant::now();
        let mut ink = Ink::new(4, closes, start);
        ink.step(start + elapsed);
        ink
    }

    #[test]
    fn the_line_through_a_finished_task_is_drawn_from_its_start() {
        let ink = gpui::black();
        assert!(at(true, DELAY).draw(Vec::new(), 10, ink).is_empty());
        let half = at(true, DELAY + DRAW / 10).draw(Vec::new(), 10, ink);
        assert_eq!(half[0].range.start, 0);
        assert!(half[0].range.end > 0 && half[0].range.end < 10);
        let whole = at(true, DELAY + DRAW).draw(Vec::new(), 10, ink);
        assert_eq!(whole[0].range, 0..10);
        assert!(at(true, DELAY + DRAW).is_dry());
        assert!(!at(true, DRAW).is_dry());
        assert!(at(false, LIFT).is_dry());
    }

    #[test]
    fn styled_words_are_struck_without_being_covered() {
        let plain = Span {
            range: 3..6,
            look: SpanLook::Hidden,
        };
        let drawn = at(true, DELAY + DRAW).draw(vec![plain], 10, gpui::black());
        let ranges: Vec<_> = drawn.into_iter().map(|span| span.range).collect();
        assert_eq!(ranges, [0..3, 3..6, 6..10]);
    }
}

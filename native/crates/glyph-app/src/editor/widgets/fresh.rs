use std::time::Duration;

use gpui::{Bounds, IntoElement as _, Pixels, point, prelude::*, px, size};
use markraft_gpui::Widget;

use super::Frame;
use crate::{
    editor::note::{Arrival, FreshBlock},
    theme::{color::fade, motion::Curve},
};

const UNFOLD: Duration = Duration::from_millis(220);
const TINT: Duration = Duration::from_millis(600);
const TINT_SHARE: f32 = 6.;
const BLOOM: Duration = Duration::from_millis(720);
const BRIGHTEST: f32 = 0.35;
const RISES: f32 = 0.18;
const LEAVES: f32 = 0.08;

pub fn covers(frame: &Frame<'_>, fresh: Option<FreshBlock>) -> Vec<Widget> {
    let Some(fresh) = fresh else {
        return Vec::new();
    };
    let Some(elapsed) = fresh.elapsed() else {
        return Vec::new();
    };
    match fresh.arrival {
        Arrival::Unfolds => unfold(frame, fresh.before, elapsed),
        Arrival::Blooms => bloom(frame, fresh.before, elapsed),
    }
}

fn share(elapsed: Duration, whole: Duration, curve: Curve) -> f32 {
    curve.sample((elapsed.as_secs_f32() / whole.as_secs_f32()).min(1.))
}

fn area(frame: &Frame<'_>, before: usize) -> Option<Bounds<Pixels>> {
    let lines = frame.lines.iter().filter(|placed| {
        let line = frame.facts.line(placed.index);
        line.is_some_and(|line| !line.ancestors().is_empty() && line.ancestor_before(0) == before)
    });
    let shapes = lines.filter_map(|line| {
        let block = frame.facts.flow(line.index)?.levels.first()?;
        let (column, shape) = (frame.column, line.bounds);
        let top = shape.top() + block.top.unwrap_or_default();
        let below = block.bottom.map(|below| line.text.bottom() + below);
        let bottom = below.unwrap_or(shape.bottom());
        Some(Bounds::from_corners(
            point(column.left() + block.left, top),
            point(column.right() - block.right, bottom),
        ))
    });
    shapes.reduce(|area, shape| area.union(&shape))
}

fn unfold(frame: &Frame<'_>, before: usize, elapsed: Duration) -> Vec<Widget> {
    let Some(area) = area(frame, before) else {
        return Vec::new();
    };
    let colors = &frame.facts.theme.colors;
    let shown = area.size.height * share(elapsed, UNFOLD, Curve::OutQuint);
    let (left, width) = (area.left(), area.size.width);
    let tint = TINT_SHARE * (1. - share(elapsed, TINT, Curve::EaseOut));
    let tinted = gpui::div()
        .size_full()
        .rounded(px(8.))
        .bg(fade(colors.interactive_accent, tint));
    let mut widgets = vec![Widget {
        bounds: Bounds::new(point(left, area.top()), size(width, shown)),
        element: tinted.into_any_element(),
    }];
    let hidden = area.size.height - shown;
    if hidden > px(0.) {
        widgets.push(Widget {
            bounds: Bounds::new(
                point(left - px(1.), area.top() + shown),
                size(width + px(2.), hidden),
            ),
            element: gpui::div()
                .size_full()
                .bg(colors.bg_primary)
                .into_any_element(),
        });
    }
    widgets
}

fn bloom(frame: &Frame<'_>, before: usize, elapsed: Duration) -> Vec<Widget> {
    let line = frame.lines.iter().find(|placed| {
        let line = frame.facts.line(placed.index);
        line.is_some_and(|line| line.ancestor_before(0) == before)
    });
    let Some((line, flow)) = line.and_then(|line| Some((line, frame.facts.flow(line.index)?)))
    else {
        return Vec::new();
    };
    let own = flow.own();
    let colors = &frame.facts.theme.colors;
    let at = share(elapsed, BLOOM, Curve::OutQuint);
    let (light, rise) = match at < BRIGHTEST {
        true => (at / BRIGHTEST, RISES * (1. - at / BRIGHTEST)),
        false => {
            let gone = (at - BRIGHTEST) / (1. - BRIGHTEST);
            (1. - gone, -LEAVES * gone)
        }
    };
    let inks = [
        colors.palette_orange,
        colors.palette_blue,
        colors.palette_red,
    ];
    let stars = inks.map(|ink| gpui::div().text_color(ink).child("*"));
    let element = gpui::div()
        .flex()
        .size_full()
        .bg(colors.bg_primary)
        .text_size(own.size)
        .line_height(own.line_height)
        .child(
            gpui::div()
                .relative()
                .flex()
                .top(own.size * rise)
                .opacity(light)
                .children(stars),
        );
    let origin = point(
        frame.column.left() + own.text_left,
        line.bounds.bottom() - flow.below - own.line_height,
    );
    vec![Widget {
        bounds: Bounds::new(origin, size(own.size * 1.4, own.line_height)),
        element: element.into_any_element(),
    }]
}

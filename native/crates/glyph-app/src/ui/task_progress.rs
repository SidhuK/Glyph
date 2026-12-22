use std::f32::consts::{FRAC_PI_2, TAU};

use gpui::{
    App, Bounds, Hsla, IntoElement, PathBuilder, Pixels, RenderOnce, Rgba, Window, canvas, div,
    point, prelude::*, px,
};

use super::Hinted as _;
use crate::{t, theme::ActiveTheme as _};

const RAMP: [(f32, [f32; 3]); 6] = [
    (0., [251., 75., 75.]),
    (0.25, [255., 168., 121.]),
    (0.5, [255., 193., 99.]),
    (0.75, [254., 255., 92.]),
    (0.9, [74., 222., 128.]),
    (1., [59., 130., 246.]),
];
const PIE: f32 = 0.45;
const RING: f32 = 2.;
const SEGMENTS: f32 = 32.;

#[derive(IntoElement)]
pub struct TaskProgress {
    completed: u32,
    total: u32,
}

impl TaskProgress {
    pub fn new(completed: u32, total: u32) -> Self {
        Self { completed, total }
    }

    fn progress(&self) -> f32 {
        if self.total == 0 {
            return 0.;
        }
        (self.completed as f32 / self.total as f32).clamp(0., 1.)
    }
}

fn progress_color(progress: f32) -> Hsla {
    let upper = RAMP
        .iter()
        .position(|(stop, _)| progress <= *stop)
        .unwrap_or(RAMP.len() - 1)
        .max(1);
    let ((from, low), (to, high)) = (RAMP[upper - 1], RAMP[upper]);
    let position = ((progress - from) / (to - from)).clamp(0., 1.);
    let channel = |index: usize| (low[index] + (high[index] - low[index]) * position) / 255.;
    Rgba {
        r: channel(0),
        g: channel(1),
        b: channel(2),
        a: 1.,
    }
    .into()
}

fn paint_pie(bounds: Bounds<Pixels>, progress: f32, color: Hsla, window: &mut Window) {
    let center = bounds.center();
    let radius = bounds.size.width / 2.;
    let mut path = PathBuilder::fill();
    path.move_to(center);
    let steps = (SEGMENTS * progress).ceil().max(1.) as usize;
    for step in 0..=steps {
        let angle = TAU * progress * step as f32 / steps as f32 - FRAC_PI_2;
        path.line_to(center + point(radius * angle.cos(), radius * angle.sin()));
    }
    path.close();
    match path.build() {
        Ok(path) => window.paint_path(path, color),
        Err(error) => tracing::warn!(%error, "a task ring could not be drawn"),
    }
}

impl RenderOnce for TaskProgress {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let progress = self.progress();
        let color = progress_color(progress);
        let size = cx.theme().scale.icon.md;
        let label = t!(
            "tasks.progress",
            completed = self.completed,
            total = self.total
        );
        div()
            .id("task-progress")
            .flex()
            .flex_none()
            .size(size)
            .items_center()
            .justify_center()
            .rounded_full()
            .border(px(RING))
            .border_color(color)
            .when(progress > 0., |ring| {
                ring.child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| paint_pie(bounds, progress, color, window),
                    )
                    .size(size * PIE),
                )
            })
            .hinted(label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_follow_the_ramp() {
        let blue = Rgba::from(progress_color(1.));
        assert!((blue.b - 246. / 255.).abs() < 0.01);
        let red = Rgba::from(progress_color(0.));
        assert!((red.r - 251. / 255.).abs() < 0.01);
        assert_eq!(TaskProgress::new(1, 0).progress(), 0.);
    }
}

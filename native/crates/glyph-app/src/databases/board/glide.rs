use std::time::{Duration, Instant};

use gpui::{Context, Pixels, Window, point, px};

use super::{
    Board,
    geometry::{LANE_PITCH, board_width},
};
use crate::theme::motion::Curve;

const GLIDE: Duration = Duration::from_millis(280);
const END_SLACK: f32 = 2.;

pub struct Glide {
    from: Pixels,
    to: Pixels,
    started: Instant,
}

impl Board {
    pub(super) fn can_scroll_next(&self) -> bool {
        let shown = self.viewport.width - self.scroll.offset().x;
        self.lanes.len() > 1 && shown < board_width(self.lanes.len()) - px(END_SLACK)
    }

    pub(super) fn scroll_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let from = self.scroll.offset().x;
        let to = (from - px(LANE_PITCH)).max(-self.scroll.max_offset().x);
        self.glide = Some(Glide {
            from,
            to,
            started: Instant::now(),
        });
        self.step_glide(window, cx);
    }

    fn step_glide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(glide) = &self.glide else {
            return;
        };
        let elapsed = glide.started.elapsed().as_secs_f32() / GLIDE.as_secs_f32();
        let progress = match cx.reduce_motion() {
            true => 1.,
            false => elapsed.min(1.),
        };
        let x = glide.from + (glide.to - glide.from) * Curve::Ease.sample(progress);
        self.scroll.set_offset(point(x, self.scroll.offset().y));
        cx.notify();
        if progress >= 1. {
            self.glide = None;
            return;
        }
        cx.on_next_frame(window, |board, window, cx| board.step_glide(window, cx));
    }
}

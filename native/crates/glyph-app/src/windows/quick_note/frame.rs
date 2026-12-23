use std::time::Duration;

use glyph_core::api::WindowFrame;
use gpui::{App, Bounds, Pixels, Size, Task, Window, point, px, size};

use crate::{
    app::update_interface_state,
    platform::{Screen, global_bounds, screens},
    windows::is_hidden,
};

pub const FRAME_KEY: &str = "quick-note";
pub const FIRST_SIZE: Size<Pixels> = size(px(680.), px(240.));
pub const SMALLEST: Size<Pixels> = size(px(420.), px(180.));
pub const SAVE_DELAY: Duration = Duration::from_millis(250);
const MIN_HEIGHT: Pixels = px(210.);
const MAX_HEIGHT: Pixels = px(620.);
const SCREEN_SHARE: f32 = 0.7;
const SAME_SIZE: Pixels = px(3.);
const MIN_VISIBLE: Size<Pixels> = size(px(200.), px(80.));

#[derive(Default)]
pub struct Frame {
    is_manual: bool,
    wanted: Option<Pixels>,
    shown: Option<Bounds<Pixels>>,
    pub saving: Option<Task<()>>,
}

fn is_same(left: Pixels, right: Pixels) -> bool {
    (left - right).abs() <= SAME_SIZE
}

pub fn fitted_height(content: Pixels, screen: Pixels) -> Pixels {
    let most = MAX_HEIGHT
        .min((screen * SCREEN_SHARE).round())
        .max(MIN_HEIGHT);
    content.round().clamp(MIN_HEIGHT, most)
}

pub fn restored(frame: &WindowFrame, areas: &[Bounds<Pixels>]) -> Option<Bounds<Pixels>> {
    let side = |length: Option<f64>, first: Pixels| length.map_or(first, |side| px(side as f32));
    let bounds = Bounds::new(
        point(px(frame.x as f32), px(frame.y as f32)),
        size(
            side(frame.width, FIRST_SIZE.width),
            side(frame.height, FIRST_SIZE.height),
        ),
    );
    let is_visible = areas.iter().any(|area| {
        let shared = area.intersect(&bounds).size;
        shared.width >= MIN_VISIBLE.width && shared.height >= MIN_VISIBLE.height
    });
    is_visible.then_some(bounds)
}

pub fn first_bounds(
    frame: Option<&WindowFrame>,
    cx: &App,
) -> (Bounds<Pixels>, Option<gpui::DisplayId>) {
    let areas: Vec<_> = screens(cx).iter().map(|screen| screen.frame).collect();
    let saved = frame.and_then(|frame| restored(frame, &areas));
    match saved.and_then(|bounds| Some((bounds, Screen::holding(bounds, cx)?))) {
        Some((bounds, screen)) => (screen.from_global(bounds), Some(screen.id)),
        None => (Bounds::centered(None, FIRST_SIZE, cx), None),
    }
}

impl Frame {
    pub fn new(saved: Option<&WindowFrame>) -> Self {
        Self {
            is_manual: saved.is_some_and(|frame| frame.width.is_some()),
            ..Self::default()
        }
    }

    pub fn fit(&mut self, content: Pixels, window: &mut Window, cx: &App) {
        if self.is_manual {
            return;
        }
        let Some(screen) = Screen::of(window, cx) else {
            return;
        };
        let height = fitted_height(content, screen.usable.size.height);
        let size = window.viewport_size();
        if is_same(size.height, height) || self.wanted.is_some_and(|last| is_same(last, height)) {
            return;
        }
        self.wanted = Some(height);
        window.resize(gpui::size(size.width, height));
    }

    pub fn changed(&mut self, window: &Window, cx: &App) -> bool {
        if is_hidden(window.window_handle().window_id(), cx) {
            return false;
        }
        let bounds = global_bounds(window, cx);
        let before = self.shown.replace(bounds);
        let Some(before) = before else {
            return false;
        };
        if before == bounds {
            return false;
        }
        let is_expected = self
            .wanted
            .is_some_and(|height| is_same(height, bounds.size.height))
            && is_same(before.size.width, bounds.size.width);
        if before.size != bounds.size && !is_expected {
            self.is_manual = true;
        }
        true
    }

    pub fn save(&self, cx: &App) {
        let Some(bounds) = self.shown else {
            return;
        };
        let side = |length: Pixels| self.is_manual.then(|| f64::from(length.as_f32()));
        let frame = WindowFrame {
            x: bounds.origin.x.as_f32().into(),
            y: bounds.origin.y.as_f32().into(),
            width: side(bounds.size.width),
            height: side(bounds.size.height),
        };
        update_interface_state(cx, move |state| {
            state.window_frames.insert(FRAME_KEY.into(), frame);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_height_follows_the_text_within_limits() {
        assert_eq!(fitted_height(px(100.), px(900.)), px(210.));
        assert_eq!(fitted_height(px(400.), px(900.)), px(400.));
        assert_eq!(fitted_height(px(4000.), px(900.)), px(620.));
        assert_eq!(fitted_height(px(4000.), px(600.)), px(420.));
        assert_eq!(fitted_height(px(4000.), px(200.)), px(210.));
    }

    #[test]
    fn a_frame_outside_every_screen_is_not_restored() {
        let screen = Bounds::new(point(px(0.), px(0.)), size(px(1440.), px(900.)));
        let frame = |x, width| WindowFrame {
            x,
            y: 100.,
            width,
            height: width.map(|_| 300.),
        };
        assert_eq!(restored(&frame(5000., None), &[screen]), None);
        assert_eq!(restored(&frame(-600., None), &[screen]), None);
        let moved = restored(&frame(40., None), &[screen]).unwrap();
        assert_eq!(moved.size, FIRST_SIZE);
        let resized = restored(&frame(40., Some(500.)), &[screen]).unwrap();
        assert_eq!(resized.size, size(px(500.), px(300.)));
    }
}

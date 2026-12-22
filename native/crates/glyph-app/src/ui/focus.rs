use gpui::{App, InteractiveElement};

use crate::theme::{ActiveTheme as _, color::fade, ring};

const RING_WIDTH: f32 = 2.;
const RING_PERCENT: f32 = 42.;
const INNER_RING_WIDTH: f32 = 1.5;
const INNER_RING_PERCENT: f32 = 55.;

pub trait FocusRing: InteractiveElement {
    fn focus_ring(self, cx: &App) -> Self {
        let color = fade(cx.theme().colors.interactive_accent, RING_PERCENT);
        self.focus_visible(move |mut style| {
            style.box_shadow = Some(vec![ring(RING_WIDTH, color)]);
            style
        })
    }

    fn inner_focus_ring(self, cx: &App) -> Self {
        let color = fade(cx.theme().colors.interactive_accent, INNER_RING_PERCENT);
        self.focus_visible(move |mut style| {
            style.box_shadow = Some(vec![ring(INNER_RING_WIDTH, color).inset()]);
            style
        })
    }
}

impl<T: InteractiveElement> FocusRing for T {}

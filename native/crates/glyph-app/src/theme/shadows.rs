use gpui::{BoxShadow, Hsla, point, px};

use super::{Theme, color::fade};

const CSS_BLUR_PER_SIGMA: f32 = 2.;

fn shadow(y: f32, blur: f32, spread: f32, color: Hsla) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(y)),
        blur_radius: px(blur / CSS_BLUR_PER_SIGMA),
        spread_radius: px(spread),
        inset: false,
    }
}

fn black(percent: f32) -> Hsla {
    gpui::black().opacity(percent / 100.)
}

pub fn ring(width: f32, color: Hsla) -> BoxShadow {
    shadow(0., 0., width, color)
}

impl Theme {
    pub fn sheet_shadow(&self) -> Vec<BoxShadow> {
        let mut shadow = self.floating_shadow();
        if !self.is_dark() {
            shadow[0] = ring(0.5, self.colors.border_strong);
        }
        shadow
    }

    pub fn floating_shadow(&self) -> Vec<BoxShadow> {
        if self.is_dark() {
            vec![
                ring(1., fade(self.colors.text_primary, 9.)),
                shadow(4., 12., 0., black(32.)),
                shadow(16., 40., 0., black(44.)),
            ]
        } else {
            vec![
                ring(0.5, self.colors.border_default),
                shadow(2., 6., 0., black(5.)),
                shadow(10., 28., 0., black(7.)),
            ]
        }
    }

    pub fn thumb_shadow(&self) -> Vec<BoxShadow> {
        vec![ring(0.5, black(16.)), shadow(1., 2., 0., black(20.))]
    }

    pub fn card_float_shadow(&self) -> Vec<BoxShadow> {
        let edge = ring(0.5, self.colors.border_strong);
        match self.is_dark() {
            true => vec![edge, shadow(8., 24., 0., black(32.))],
            false => vec![edge, shadow(2., 10., 0., black(6.))],
        }
    }

    pub fn side_peek_shadow(&self) -> Vec<BoxShadow> {
        let (near, far) = if self.is_dark() {
            (24., 48.)
        } else {
            (6., 20.)
        };
        vec![
            ring(1., fade(self.colors.border_default, 88.)),
            shadow(2., 6., 0., black(near)),
            shadow(16., 40., -8., black(far)),
        ]
    }

    pub fn overlay_shadow(&self) -> Vec<BoxShadow> {
        let strength = if self.is_dark() { 36. } else { 13. };
        vec![shadow(12., 32., 0., black(strength))]
    }

    pub fn selected_ring(&self) -> Vec<BoxShadow> {
        vec![
            ring(3., self.colors.interactive_accent),
            ring(1.5, self.colors.bg_primary),
        ]
    }

    pub fn card_shadow(&self) -> Vec<BoxShadow> {
        let near = if self.is_dark() { 25. } else { 5. };
        let far = match self.is_dark() {
            true => shadow(6., 16., -4., black(35.)),
            false => shadow(5., 14., -4., black(9.)),
        };
        vec![
            ring(0.5, fade(self.colors.text_primary, 9.)),
            shadow(1., 2., 0., black(near)),
            far,
        ]
    }

    pub fn raised_card_shadow(&self) -> Vec<BoxShadow> {
        vec![
            ring(0.5, fade(self.colors.text_primary, 9.)),
            shadow(2., 4., 0., black(6.)),
            shadow(12., 26., -6., black(17.)),
        ]
    }

    pub fn canvas_shadow(&self) -> Vec<BoxShadow> {
        let (line, drop) = if self.is_dark() {
            (88., 28.)
        } else {
            (72., 6.)
        };
        vec![
            ring(1., fade(self.colors.border_default, line)),
            shadow(1., 3., 0., black(drop)),
        ]
    }
}

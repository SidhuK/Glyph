use gpui::{Pixels, px};

pub const MIN_UI_FONT_SIZE: f32 = 7.;
pub const MAX_UI_FONT_SIZE: f32 = 40.;
pub const MIN_EDITOR_FONT_SIZE: f32 = 10.;
pub const MAX_EDITOR_FONT_SIZE: f32 = 40.;
pub const DEFAULT_UI_FONT_SIZE: f32 = 14.;
pub const DEFAULT_EDITOR_FONT_SIZE: f32 = 16.;

const BASE_REM: f32 = 16.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextScale {
    pub xs2: Pixels,
    pub xs: Pixels,
    pub sm: Pixels,
    pub base: Pixels,
    pub md: Pixels,
    pub xl: Pixels,
    pub xl3: Pixels,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IconScale {
    pub xs: Pixels,
    pub sm: Pixels,
    pub md: Pixels,
    pub lg: Pixels,
    pub xl: Pixels,
    pub xl2: Pixels,
    pub xl3: Pixels,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    pub factor: f32,
    pub rem: Pixels,
    pub text: TextScale,
    pub icon: IconScale,
}

impl Scale {
    pub fn new(ui_font_size: f32, display_boost: f32) -> Self {
        let size = ui_font_size.clamp(MIN_UI_FONT_SIZE, MAX_UI_FONT_SIZE);
        let factor = size / DEFAULT_UI_FONT_SIZE * display_boost;
        let base = DEFAULT_UI_FONT_SIZE * factor;
        let text = |ratio: f32| px(base * ratio / 14.);
        let icon = |ratio: f32| px((base * ratio).round());
        Self {
            factor,
            rem: px(BASE_REM * factor),
            text: TextScale {
                xs2: text(11.),
                xs: text(12.),
                sm: text(13.),
                base: text(14.),
                md: text(16.),
                xl: text(20.),
                xl3: text(28.),
            },
            icon: IconScale {
                xs: icon(0.8),
                sm: icon(0.9),
                md: icon(1.),
                lg: icon(8. / 7.),
                xl: icon(9. / 7.),
                xl2: icon(1.7),
                xl3: icon(2.3),
            },
        }
    }

    pub fn px(&self, value: f32) -> Pixels {
        px((value * self.factor).round())
    }

    pub fn leading(&self, text: Pixels, ratio: f32) -> Pixels {
        (text * ratio).floor()
    }
}

pub fn compact_display_boost(screen_width: f32) -> f32 {
    match screen_width {
        width if width <= 0. => 1.,
        width if width <= 1366. => 1.12,
        width if width <= 1512. => 1.08,
        _ => 1.,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CornerStyle {
    #[default]
    Default,
    Sharp,
    Round,
}

impl CornerStyle {
    pub const ALL: [Self; 3] = [Self::Default, Self::Sharp, Self::Round];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Sharp => "sharp",
            Self::Round => "round",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|style| style.id() == id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radii {
    pub r2: Pixels,
    pub r3: Pixels,
    pub sm: Pixels,
    pub md: Pixels,
    pub r7: Pixels,
    pub r8: Pixels,
    pub lg: Pixels,
    pub xl: Pixels,
    pub xl2: Pixels,
    pub xl3: Pixels,
}

impl From<CornerStyle> for Radii {
    fn from(style: CornerStyle) -> Self {
        let sizes = match style {
            CornerStyle::Default => [2., 3., 4., 6., 7., 8., 10., 14., 18., 24.],
            CornerStyle::Sharp => [0.; 10],
            CornerStyle::Round => [4., 5., 8., 12., 14., 16., 18., 22., 28., 36.],
        };
        let [r2, r3, sm, md, r7, r8, lg, xl, xl2, xl3] = sizes.map(px);
        Self {
            r2,
            r3,
            sm,
            md,
            r7,
            r8,
            lg,
            xl,
            xl2,
            xl3,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_web_type_scale_on_a_compact_display() {
        let scale = Scale::new(14., compact_display_boost(1440.));
        assert_eq!(scale.rem, px(17.28));
        assert!((scale.text.base - px(15.12)).abs() < px(0.001));
        assert!((scale.text.sm - px(14.04)).abs() < px(0.001));
        assert_eq!(scale.icon.md, px(15.));
        assert_eq!(scale.px(48.), px(52.));
    }
}

use gpui::{FontWeight, Hsla, Pixels, SharedString, px};

use crate::{
    editor::{
        EditorMode,
        options::{EditorSettings, WidthMode},
    },
    theme::Theme,
};

const NARROW_WINDOW: Pixels = px(760.);
const HEADING_SCALES: [f32; 6] = [1.85, 1.45, 1.2, 1., 0.9, 0.9];
const NARROW_HEADING_SCALES: [f32; 6] = [1.4, 1.2, 1., 1., 0.9, 0.9];
const HEADING_LEADING: [f32; 6] = [1.2, 1.3, 1.36, 1.32, 1.32, 1.32];
const NARROW_HEADING_LEADING: [f32; 6] = [1.28, 1.32, 1.38, 1.32, 1.32, 1.32];
const HEADING_WEIGHTS: [FontWeight; 6] = [
    FontWeight::BOLD,
    FontWeight::SEMIBOLD,
    FontWeight::SEMIBOLD,
    FontWeight::MEDIUM,
    FontWeight::MEDIUM,
    FontWeight::MEDIUM,
];
pub const BODY_LEADING: f32 = 1.68;
pub const RAIL_GAP: Pixels = px(6.);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeadingLook {
    pub size: Pixels,
    pub line_height: Pixels,
    pub weight: FontWeight,
    pub color: Hsla,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Metrics {
    pub size: Pixels,
    pub line_height: Pixels,
    pub font: SharedString,
    pub headings: [HeadingLook; 6],
    pub heading_above: Pixels,
    pub heading_below: Pixels,
    pub column: Option<Pixels>,
    pub left: Pixels,
    pub right: Pixels,
    pub toggle_rail: Pixels,
    pub level_rail: Pixels,
    pub narrow: bool,
    pub mode: EditorMode,
    pub settings: EditorSettings,
}

fn within(low: f32, value: Pixels, high: f32) -> Pixels {
    value.max(px(low)).min(px(high))
}

pub fn leading(size: Pixels, ratio: f32) -> Pixels {
    (size * ratio).floor()
}

impl Metrics {
    pub fn new(
        theme: &Theme,
        settings: EditorSettings,
        mode: EditorMode,
        window_width: Pixels,
    ) -> Self {
        let size = theme.fonts.editor_size;
        let narrow = window_width <= NARROW_WINDOW;
        let editing = mode != EditorMode::Preview;
        let (scales, leadings) = if narrow {
            (NARROW_HEADING_SCALES, NARROW_HEADING_LEADING)
        } else {
            (HEADING_SCALES, HEADING_LEADING)
        };
        let palette = settings.heading_palette.colors(theme);
        let colorful = settings.colorful_headings && editing;
        let headings = std::array::from_fn(|level| HeadingLook {
            size: size * scales[level],
            line_height: leading(size * scales[level], leadings[level]),
            weight: HEADING_WEIGHTS[level],
            color: match level {
                _ if colorful => palette[level],
                5 => theme.colors.text_secondary,
                _ => theme.colors.editor_body_color,
            },
        });
        let (column, gutter, compact) = match settings.width {
            WidthMode::Compact => (
                Some(px(720.)),
                within(24., window_width * 0.06, 64.),
                within(14., window_width * 0.03, 28.),
            ),
            WidthMode::Comfortable => (
                Some(px(860.)),
                within(14., window_width * 0.03, 36.),
                within(10., window_width * 0.024, 22.),
            ),
            WidthMode::Wide => (None, px(12.), px(12.)),
        };
        let (toggle_rail, level_rail) = (size * 0.8, size * 1.2);
        let rails = toggle_rail + level_rail + RAIL_GAP * 2.;
        let railed = editing && !narrow;
        Self {
            size,
            line_height: leading(size, BODY_LEADING),
            font: theme.fonts.editor.clone(),
            headings,
            heading_above: if narrow { px(16.) } else { px(18.) },
            heading_below: if narrow { px(8.) } else { px(10.) },
            column,
            left: match (railed, editing) {
                (true, _) => compact + rails,
                (false, true) => compact,
                (false, false) => gutter,
            },
            right: if railed && settings.width == WidthMode::Wide {
                compact + rails
            } else {
                gutter
            },
            toggle_rail,
            level_rail,
            narrow,
            mode,
            settings,
        }
    }

    pub fn shows_prefixes(&self) -> bool {
        self.settings.heading_prefixes && self.mode == EditorMode::Edit && !self.narrow
    }
}

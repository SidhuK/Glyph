use std::sync::Arc;

use gpui::{FontWeight, Hsla, Pixels, SharedString, TextSystem, font, px};

use crate::{
    editor::{
        EditorMode,
        options::{EditorSettings, WidthMode},
    },
    theme::{Scale, Theme},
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
    pub line_ratio: f32,
    pub font: SharedString,
    pub headings: [HeadingLook; 6],
    pub scale: Scale,
    pub heading_above: Pixels,
    pub heading_below: Pixels,
    pub column: Option<Pixels>,
    pub gutter: Pixels,
    pub left: Pixels,
    pub right: Pixels,
    pub toggle_rail: Pixels,
    pub level_rail: Pixels,
    pub narrow: bool,
    pub footnotes: FootnoteWidths,
    pub mode: EditorMode,
    pub settings: EditorSettings,
    pub previews: bool,
}

const FIRST_LETTER: u32 = 32;
const LETTERS: u32 = 95;
const WIDEST_LETTER: f32 = 1.;
pub const FOOTNOTE_SCALE: f32 = 0.75;

#[derive(Clone, Debug, PartialEq)]
pub struct FootnoteWidths {
    letters: Arc<[f32]>,
    separator: f32,
}

impl FootnoteWidths {
    fn new(family: SharedString, text: &TextSystem) -> Self {
        let body = font(family);
        let mut mark = body.clone();
        mark.weight = FontWeight::SEMIBOLD;
        let width = |id, letter| {
            text.advance(id, px(1.), letter)
                .map_or(WIDEST_LETTER, |size| f32::from(size.width))
        };
        let (body, mark) = (text.resolve_font(&body), text.resolve_font(&mark));
        let known = (FIRST_LETTER..FIRST_LETTER + LETTERS).filter_map(char::from_u32);
        Self {
            letters: known.map(|letter| width(mark, letter)).collect(),
            separator: width(body, ':') + width(body, ' '),
        }
    }

    pub fn mark(&self, label: &str, size: Pixels) -> Pixels {
        let ems: f32 = label
            .chars()
            .map(|letter| {
                let slot = u32::from(letter).checked_sub(FIRST_LETTER);
                let known = slot.and_then(|slot| self.letters.get(slot as usize));
                known.copied().unwrap_or(WIDEST_LETTER)
            })
            .sum();
        size * FOOTNOTE_SCALE * ems + px(2.)
    }

    pub fn whole(&self, label: &str, size: Pixels) -> Pixels {
        self.mark(label, size) + size * self.separator
    }
}

fn within(low: f32, value: Pixels, high: f32) -> Pixels {
    value.max(px(low)).min(px(high))
}

pub fn leading(size: Pixels, ratio: f32) -> Pixels {
    (size * ratio).floor()
}

type PageWidths = (Option<Pixels>, Pixels, Pixels);

fn page_widths(width: WidthMode, window_width: Pixels) -> PageWidths {
    match width {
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
    }
}

pub fn page_gutter(width: WidthMode, window_width: Pixels) -> Pixels {
    let (_, gutter, _) = page_widths(width, window_width);
    gutter
}

impl Metrics {
    pub fn new(
        theme: &Theme,
        settings: EditorSettings,
        mode: EditorMode,
        window_width: Pixels,
        text: &TextSystem,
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
        let (column, gutter, compact) = page_widths(settings.width, window_width);
        let (toggle_rail, level_rail) = (size * 0.8, size * 1.2);
        let rails = toggle_rail + level_rail + RAIL_GAP * 2.;
        let raw = mode.is_raw();
        let railed = editing && !narrow && !raw;
        Self {
            size,
            line_height: leading(size, BODY_LEADING),
            line_ratio: BODY_LEADING,
            font: theme.fonts.editor.clone(),
            headings,
            scale: theme.scale,
            heading_above: theme.scale.px(16.) + if narrow { px(0.) } else { px(2.) },
            heading_below: theme.scale.px(8.) + if narrow { px(0.) } else { px(2.) },
            column,
            gutter,
            left: match (railed, editing) {
                (true, _) => compact + rails,
                (false, true) => compact,
                (false, false) => gutter,
            },
            right: match settings.width {
                _ if raw => compact,
                WidthMode::Wide if railed => compact + rails,
                _ => gutter,
            },
            toggle_rail,
            level_rail,
            narrow,
            footnotes: FootnoteWidths::new(theme.fonts.editor.clone(), text),
            mode,
            settings,
            previews: true,
        }
    }

    pub fn flush(&self) -> Self {
        let mut metrics = self.clone();
        metrics.mode = EditorMode::Preview;
        metrics.settings.collapsible_headings = false;
        metrics.settings.collapsible_lists = false;
        metrics.settings.heading_prefixes = false;
        metrics.column = None;
        metrics.previews = false;
        (metrics.left, metrics.right) = (px(0.), px(0.));
        metrics
    }

    pub fn sized(mut self, size: Pixels, ratio: f32) -> Self {
        let scale = size / self.size;
        for heading in &mut self.headings {
            heading.size *= scale;
            heading.line_height *= scale;
        }
        self.toggle_rail *= scale;
        self.level_rail *= scale;
        self.size = size;
        self.line_ratio = ratio;
        self.line_height = leading(size, ratio);
        self
    }

    pub fn shows_prefixes(&self) -> bool {
        self.settings.heading_prefixes && self.mode == EditorMode::Edit && !self.narrow
    }
}

use gpui::Hsla;

use crate::theme::{
    TextColor, Theme,
    color::{fade, hex, mix_oklab, oklch, to_oklch},
};

const LEAST_CHROMA: f32 = 0.13;
const MOST_DARK_CHROMA: f32 = 0.15;
const CARD_ON_DARK: f32 = 90.;
const LEVELS: [f32; 4] = [12., 22., 35., 52.];
const EMPTY_DAY: f32 = 5.;
const ACCENT_IN_INK: f32 = 35.;
const INK_LIGHTNESS: f32 = 0.8;
const INK_CHROMA: f32 = 0.75;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct FolderColors {
    pub body: Hsla,
    pub light: Hsla,
    pub shade: Hsla,
    pub back: Hsla,
    pub mark: Hsla,
}

fn lightness(color: TextColor, is_dark: bool) -> f32 {
    match color {
        TextColor::Orange => 0.72,
        TextColor::Yellow if is_dark => 0.86,
        TextColor::Yellow => 0.79,
        _ => 0.69,
    }
}

impl FolderColors {
    pub fn of(color: Option<TextColor>, theme: &Theme) -> Self {
        let Some(color) = color else {
            return Self {
                body: oklch([0.925, 0.027, 78.]),
                light: oklch([0.955, 0.02, 78.]),
                shade: oklch([0.885, 0.032, 76.]),
                back: oklch([0.85, 0.035, 76.]),
                mark: oklch([0.66, 0.045, 72.]),
            };
        };
        let [_, chroma, hue] = to_oklch(color.resolve(theme));
        let chroma = match theme.is_dark() {
            true => chroma.clamp(LEAST_CHROMA, MOST_DARK_CHROMA),
            false => chroma.max(LEAST_CHROMA),
        };
        let body = oklch([lightness(color, theme.is_dark()), chroma, hue]);
        let art = match color {
            TextColor::Gray => oklch([0.72, 0.01, 260.]),
            _ => body,
        };
        Self {
            body: art,
            light: mix_oklab(art, 76., gpui::white()),
            shade: mix_oklab(art, 90., gpui::black()),
            back: mix_oklab(art, 80., gpui::black()),
            mark: gpui::white(),
        }
    }

    pub fn mini(color: Option<TextColor>, theme: &Theme) -> Hsla {
        let colors = Self::of(color, theme);
        match color {
            Some(TextColor::Gray) => {
                let [_, chroma, hue] = to_oklch(TextColor::Gray.resolve(theme));
                oklch([0.69, chroma.max(LEAST_CHROMA), hue])
            }
            Some(_) => colors.body,
            None => colors.back,
        }
    }
}

pub(super) fn card_fill(theme: &Theme) -> Hsla {
    match theme.is_dark() {
        true => mix_oklab(theme.colors.bg_primary, CARD_ON_DARK, hex(0xffffff)),
        false => theme.colors.bg_primary,
    }
}

pub(super) fn day_colors(folder: Option<TextColor>, theme: &Theme) -> [Hsla; 5] {
    let colors = &theme.colors;
    let ink = match folder {
        Some(color) => {
            let [_, chroma, hue] = to_oklch(color.resolve(theme));
            let share = if theme.is_dark() { 1. } else { INK_LIGHTNESS };
            let lightness = lightness(color, theme.is_dark()) * share;
            oklch([lightness, chroma * INK_CHROMA, hue])
        }
        None => mix_oklab(
            colors.interactive_accent,
            ACCENT_IN_INK,
            colors.text_primary,
        ),
    };
    let level = |percent| mix_oklab(ink, percent, colors.bg_primary);
    let [low, medium, high, highest] = LEVELS.map(level);
    let empty = crate::theme::color::mix(colors.text_primary, EMPTY_DAY, colors.bg_primary);
    [empty, low, medium, high, highest]
}

pub(super) fn faint(color: Hsla) -> Hsla {
    fade(color, 0.)
}

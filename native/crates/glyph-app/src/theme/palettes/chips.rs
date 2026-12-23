use gpui::Hsla;

use crate::theme::{
    Theme,
    color::{fade, mix},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TagTone {
    Red,
    Orange,
    Yellow,
    Green,
    Cyan,
    Blue,
    Purple,
}

impl TagTone {
    pub const ALL: [Self; 7] = [
        Self::Red,
        Self::Orange,
        Self::Yellow,
        Self::Green,
        Self::Cyan,
        Self::Blue,
        Self::Purple,
    ];

    pub fn for_name(name: &str) -> Self {
        let key = name.trim().trim_start_matches('#').to_lowercase();
        let hash = key.encode_utf16().fold(0i64, |hash, unit| {
            i64::from(unit) + (i64::from((hash as i32) << 5) - hash)
        });
        Self::ALL[(hash.unsigned_abs() % Self::ALL.len() as u64) as usize]
    }

    pub fn base(self, theme: &Theme) -> Hsla {
        let colors = &theme.colors;
        match self {
            Self::Red => colors.palette_red,
            Self::Orange => colors.palette_orange,
            Self::Yellow => colors.palette_yellow,
            Self::Green => colors.palette_green,
            Self::Cyan => colors.palette_cyan,
            Self::Blue => colors.palette_blue,
            Self::Purple => colors.palette_purple,
        }
    }

    pub fn dot(self, theme: &Theme) -> Hsla {
        self.base(theme)
    }

    pub fn resolve(self, theme: &Theme) -> ChipColors {
        ChipColors::new(theme, self.base(theme))
    }

    pub fn resolve_clear(self, theme: &Theme) -> ChipColors {
        ChipColors::on(gpui::transparent_black(), theme, self.base(theme))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChipColors {
    pub fill: Hsla,
    pub fill_hover: Hsla,
    pub ink: Hsla,
    pub ink_parent: Hsla,
    pub ink_quiet: Hsla,
    pub edge: Hsla,
    pub edge_hover: Hsla,
}

impl ChipColors {
    pub fn new(theme: &Theme, tone: Hsla) -> Self {
        Self::on(theme.colors.bg_primary, theme, tone)
    }

    fn on(ground: Hsla, theme: &Theme, tone: Hsla) -> Self {
        if theme.is_dark() {
            let ink = mix(tone, 62., gpui::white());
            let edge = fade(tone, 24.);
            Self {
                fill: mix(tone, 20., ground),
                fill_hover: mix(tone, 26., ground),
                ink,
                ink_parent: fade(ink, 68.),
                ink_quiet: fade(ink, 45.),
                edge,
                edge_hover: edge,
            }
        } else {
            let ink = mix(tone, 74., theme.colors.text_primary);
            Self {
                fill: mix(tone, 9., ground),
                fill_hover: mix(tone, 15., ground),
                ink,
                ink_parent: fade(ink, 60.),
                ink_quiet: fade(ink, 45.),
                edge: fade(tone, 20.),
                edge_hover: fade(tone, 34.),
            }
        }
    }
}

pub fn database_value_tone(theme: &Theme, value: &str) -> Hsla {
    let colors = &theme.colors;
    let tones = [
        colors.color_blue_500,
        colors.color_orange_dark_400,
        colors.color_green_500,
        colors.palette_purple,
        colors.color_yellow_500,
        colors.color_red_500,
    ];
    let seed = value.trim().to_lowercase();
    let hash = seed
        .trim_start_matches('#')
        .encode_utf16()
        .fold(0u32, |hash, unit| {
            hash.wrapping_mul(31).wrapping_add(u32::from(unit))
        });
    tones[hash as usize % tones.len()]
}

pub fn tone_text(theme: &Theme, tone: Hsla) -> Hsla {
    mix(tone, 78., theme.colors.text_primary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_tones_ignore_hash_and_case() {
        assert_eq!(TagTone::for_name("#Testing"), TagTone::for_name("testing"));
        for (name, tone) in [
            ("work", TagTone::Purple),
            ("project/alpha-launch-2026", TagTone::Green),
            ("café", TagTone::Cyan),
            ("reading list for the long winter", TagTone::Green),
        ] {
            assert_eq!(TagTone::for_name(name), tone, "{name}");
        }
    }
}

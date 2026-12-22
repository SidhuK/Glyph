use gpui::{Hsla, SharedString};

use super::{
    Theme,
    color::{fade, hex, mix},
};
use crate::i18n::translate;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextColor {
    Gray,
    Brown,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
    Red,
}

impl TextColor {
    pub const ALL: [Self; 8] = [
        Self::Gray,
        Self::Brown,
        Self::Orange,
        Self::Yellow,
        Self::Green,
        Self::Blue,
        Self::Purple,
        Self::Red,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Gray => "gray",
            Self::Brown => "brown",
            Self::Orange => "orange",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Blue => "blue",
            Self::Purple => "purple",
            Self::Red => "red",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|color| color.id() == id)
    }

    pub fn label(self) -> SharedString {
        translate(&format!("editor:colors.{}", self.id()), None, &[])
    }

    pub fn resolve(self, theme: &Theme) -> Hsla {
        let colors = &theme.colors;
        match self {
            Self::Gray => colors.text_color_gray,
            Self::Brown => colors.text_color_brown,
            Self::Orange => colors.text_color_orange,
            Self::Yellow => colors.text_color_yellow,
            Self::Green => colors.text_color_green,
            Self::Blue => colors.text_color_blue,
            Self::Purple => colors.text_color_purple,
            Self::Red => colors.text_color_red,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HighlightColor {
    Yellow,
    Blue,
    Green,
    Red,
}

impl HighlightColor {
    pub const ALL: [Self; 4] = [Self::Yellow, Self::Blue, Self::Green, Self::Red];

    pub fn resolve(self, theme: &Theme) -> Hsla {
        let colors = &theme.colors;
        match self {
            Self::Yellow => colors.highlight_yellow,
            Self::Blue => colors.highlight_blue,
            Self::Green => colors.highlight_green,
            Self::Red => colors.highlight_red,
        }
    }
}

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

    fn base(self, theme: &Theme) -> Hsla {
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

    pub fn resolve(self, theme: &Theme) -> ChipColors {
        ChipColors::new(theme, self.base(theme))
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
        let ground = theme.colors.bg_primary;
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CodeColors {
    pub comment: Hsla,
    pub keyword: Hsla,
    pub string: Hsla,
    pub number: Hsla,
    pub title: Hsla,
    pub kind: Hsla,
    pub meta: Hsla,
    pub variable: Hsla,
}

impl CodeColors {
    pub fn of(theme: &Theme) -> Self {
        let colors = &theme.colors;
        Self {
            comment: colors.text_tertiary,
            keyword: colors.palette_purple,
            string: colors.palette_green,
            number: colors.palette_orange,
            title: colors.palette_blue,
            kind: colors.palette_yellow,
            meta: colors.palette_cyan,
            variable: colors.palette_red,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HeadingPalette {
    Theme,
    #[default]
    Classy,
    Seaside,
    Woodland,
    Sunset,
    Candy,
}

impl HeadingPalette {
    pub const ALL: [Self; 6] = [
        Self::Theme,
        Self::Classy,
        Self::Seaside,
        Self::Woodland,
        Self::Sunset,
        Self::Candy,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Theme => "theme",
            Self::Classy => "classy",
            Self::Seaside => "seaside",
            Self::Woodland => "woodland",
            Self::Sunset => "sunset",
            Self::Candy => "candy",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|palette| palette.id() == id)
    }

    pub fn colors(self, theme: &Theme) -> [Hsla; 6] {
        let dark = theme.is_dark();
        let pick = |light: [u32; 6], night: [u32; 6]| if dark { night } else { light }.map(hex);
        match self {
            Self::Theme => {
                let colors = &theme.colors;
                [
                    colors.palette_red,
                    colors.palette_orange,
                    colors.palette_yellow,
                    colors.palette_green,
                    colors.palette_blue,
                    colors.palette_purple,
                ]
                .map(|slot| mix(slot, 85., colors.text_primary))
            }
            Self::Classy => pick(
                [0xbe3d61, 0xa45f12, 0x267d4c, 0x2a74c9, 0x7a57d1, 0x9b5b2f],
                [0xed86a2, 0xe6a457, 0x67c58d, 0x72a9e8, 0xa891eb, 0xd99a6d],
            ),
            Self::Seaside => pick(
                [0x006d77, 0x147d92, 0x3a6f8f, 0x9b4f66, 0xb4533e, 0x6f5a2a],
                [0x5dc0c8, 0x63b3cc, 0x83a6d9, 0xe19ab5, 0xf0a68d, 0xd4ba72],
            ),
            Self::Woodland => pick(
                [0x52602f, 0x3f6d48, 0x7c6a2a, 0xa65f24, 0x8f4b3e, 0x645382],
                [0xa9bd72, 0x7fba8b, 0xd3bd67, 0xe5aa66, 0xd9907f, 0xb6a4d2],
            ),
            Self::Sunset => pick(
                [0xc83e4d, 0xa96700, 0x147a9c, 0x16815f, 0x6246b5, 0x9b3e96],
                [0xff7c8c, 0xffc45b, 0x57c7e8, 0x4fd5a5, 0xa998ff, 0xe582d7],
            ),
            Self::Candy => pick(
                [0xc2185b, 0x9c278b, 0x6b2ca6, 0x3c3aa1, 0x3567c8, 0x157b9a],
                [0xff70ad, 0xe878d8, 0xbd8cf5, 0x918cff, 0x76a2ff, 0x61d3ed],
            ),
        }
    }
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

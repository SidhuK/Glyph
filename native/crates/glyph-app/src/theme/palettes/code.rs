use gpui::Hsla;

use crate::theme::{
    Theme,
    color::{hex, mix},
};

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

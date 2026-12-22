use crate::string_enum::string_enum;

string_enum! {
    pub enum HeadingPaletteId {
        Theme => "theme",
        Classy => "classy",
        Seaside => "seaside",
        Woodland => "woodland",
        Sunset => "sunset",
        Candy => "candy",
    } default Classy
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadingColors {
    ThemePalette {
        slots: [&'static str; 6],
        percent_toward_slot: u8,
    },
    Fixed {
        light: [u32; 6],
        dark: [u32; 6],
    },
}

pub fn heading_palette(id: HeadingPaletteId) -> HeadingColors {
    match id {
        HeadingPaletteId::Theme => HeadingColors::ThemePalette {
            slots: ["red", "orange", "yellow", "green", "blue", "purple"],
            percent_toward_slot: 85,
        },
        HeadingPaletteId::Classy => HeadingColors::Fixed {
            light: [0xbe3d61, 0xa45f12, 0x267d4c, 0x2a74c9, 0x7a57d1, 0x9b5b2f],
            dark: [0xed86a2, 0xe6a457, 0x67c58d, 0x72a9e8, 0xa891eb, 0xd99a6d],
        },
        HeadingPaletteId::Seaside => HeadingColors::Fixed {
            light: [0x006d77, 0x147d92, 0x3a6f8f, 0x9b4f66, 0xb4533e, 0x6f5a2a],
            dark: [0x5dc0c8, 0x63b3cc, 0x83a6d9, 0xe19ab5, 0xf0a68d, 0xd4ba72],
        },
        HeadingPaletteId::Woodland => HeadingColors::Fixed {
            light: [0x52602f, 0x3f6d48, 0x7c6a2a, 0xa65f24, 0x8f4b3e, 0x645382],
            dark: [0xa9bd72, 0x7fba8b, 0xd3bd67, 0xe5aa66, 0xd9907f, 0xb6a4d2],
        },
        HeadingPaletteId::Sunset => HeadingColors::Fixed {
            light: [0xc83e4d, 0xa96700, 0x147a9c, 0x16815f, 0x6246b5, 0x9b3e96],
            dark: [0xff7c8c, 0xffc45b, 0x57c7e8, 0x4fd5a5, 0xa998ff, 0xe582d7],
        },
        HeadingPaletteId::Candy => HeadingColors::Fixed {
            light: [0xc2185b, 0x9c278b, 0x6b2ca6, 0x3c3aa1, 0x3567c8, 0x157b9a],
            dark: [0xff70ad, 0xe878d8, 0xbd8cf5, 0x918cff, 0x76a2ff, 0x61d3ed],
        },
    }
}

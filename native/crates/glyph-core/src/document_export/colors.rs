use crate::text_color::TextColor;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Rgb(pub u32);

pub(super) const YELLOW_MARK: Rgb = Rgb(0xfd_ee_af);

const NAMES: [(&str, u32); 24] = [
    ("black", 0x00_00_00),
    ("white", 0xff_ff_ff),
    ("gray", 0x80_80_80),
    ("grey", 0x80_80_80),
    ("silver", 0xc0_c0_c0),
    ("red", 0xff_00_00),
    ("maroon", 0x80_00_00),
    ("crimson", 0xdc_14_3c),
    ("tomato", 0xff_63_47),
    ("orange", 0xff_a5_00),
    ("gold", 0xff_d7_00),
    ("yellow", 0xff_ff_00),
    ("olive", 0x80_80_00),
    ("lime", 0x00_ff_00),
    ("green", 0x00_80_00),
    ("teal", 0x00_80_80),
    ("aqua", 0x00_ff_ff),
    ("cyan", 0x00_ff_ff),
    ("blue", 0x00_00_ff),
    ("navy", 0x00_00_80),
    ("purple", 0x80_00_80),
    ("magenta", 0xff_00_ff),
    ("pink", 0xff_c0_cb),
    ("brown", 0xa5_2a_2a),
];

impl Rgb {
    pub fn hex(self) -> String {
        format!("{:06X}", self.0)
    }

    pub fn of_text(color: TextColor) -> Self {
        Self(match color {
            TextColor::Gray => 0x78_77_74,
            TextColor::Brown => 0xac_73_4a,
            TextColor::Orange => 0xcf_6c_04,
            TextColor::Yellow => 0xb4_7c_09,
            TextColor::Green => 0x44_83_61,
            TextColor::Blue => 0x33_7e_a9,
            TextColor::Purple => 0x90_65_b0,
            TextColor::Red => 0xd4_4c_47,
        })
    }

    pub fn of_highlight(name: &str) -> Option<Self> {
        Some(match name {
            "yellow" => YELLOW_MARK,
            "blue" => Self(0xd6_e5_ee),
            "green" => Self(0xd6_e4_dc),
            "red" => Self(0xf7_df_de),
            _ => return None,
        })
    }

    pub fn parse(css: &str) -> Option<Self> {
        let css = css.trim().to_ascii_lowercase();
        if let Some(hex) = css.strip_prefix('#') {
            return Self::from_hex(hex);
        }
        if let Some(parts) = css
            .strip_prefix("rgba(")
            .or_else(|| css.strip_prefix("rgb("))
        {
            return Self::from_parts(parts.strip_suffix(')')?);
        }
        let named = NAMES.iter().find(|(name, _)| *name == css);
        named.map(|(_, value)| Self(*value))
    }

    fn from_hex(hex: &str) -> Option<Self> {
        let digit = |at: usize| {
            hex.get(at..=at)
                .and_then(|x| u32::from_str_radix(x, 16).ok())
        };
        match hex.len() {
            3 | 4 => (0..3).try_fold(0, |all, at| Some((all << 8) | (digit(at)? * 17))),
            6 | 8 => (0..6).try_fold(0, |all, at| Some(all << 4 | digit(at)?)),
            _ => None,
        }
        .map(Self)
    }

    fn from_parts(parts: &str) -> Option<Self> {
        let parts = parts.split([',', ' ', '/']).filter(|part| !part.is_empty());
        let numbers: Vec<f32> = parts.map(css_number).collect::<Option<_>>()?;
        let [red, green, blue, ref rest @ ..] = numbers[..] else {
            return None;
        };
        let alpha = rest.first().map_or(1., |alpha| alpha.clamp(0., 1.));
        let solid = [red, green, blue].map(|part| {
            let part = part.clamp(0., 255.);
            (255. - (255. - part) * alpha).round() as u32
        });
        Some(Self(solid.into_iter().fold(0, |all, part| all << 8 | part)))
    }
}

fn css_number(text: &str) -> Option<f32> {
    match text.strip_suffix('%') {
        Some(percent) => percent.parse::<f32>().ok().map(|value| value * 2.55),
        None => text.parse().ok(),
    }
}

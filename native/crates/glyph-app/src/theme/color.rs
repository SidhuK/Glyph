use gpui::{Hsla, Rgba};

pub fn hex(value: u32) -> Hsla {
    gpui::rgb(value).into()
}

pub fn from_channels([r, g, b, a]: [f32; 4]) -> Hsla {
    Rgba { r, g, b, a }.into()
}

pub fn parse_hex(value: &str) -> Option<Hsla> {
    let digits = value.trim().strip_prefix('#')?;
    let expanded = match digits.len() {
        3 => digits.chars().flat_map(|digit| [digit, digit]).collect(),
        6 => digits.to_owned(),
        _ => return None,
    };
    u32::from_str_radix(&expanded, 16).ok().map(hex)
}

pub fn mix(color: Hsla, percent: f32, into: Hsla) -> Hsla {
    mix_channels(
        color,
        percent,
        into,
        |rgba| [rgba.r, rgba.g, rgba.b],
        |rgb| rgb,
    )
}

pub fn mix_oklab(color: Hsla, percent: f32, into: Hsla) -> Hsla {
    mix_channels(color, percent, into, to_oklab, from_oklab)
}

pub fn oklch([lightness, chroma, hue]: [f32; 3]) -> Hsla {
    let angle = hue.to_radians();
    let [r, g, b] = from_oklab([lightness, chroma * angle.cos(), chroma * angle.sin()])
        .map(|channel| channel.clamp(0., 1.));
    from_channels([r, g, b, 1.])
}

pub fn to_oklch(color: Hsla) -> [f32; 3] {
    let [lightness, a, b] = to_oklab(color.into());
    [lightness, a.hypot(b), b.atan2(a).to_degrees()]
}

pub fn fade(color: Hsla, percent: f32) -> Hsla {
    color.opacity(percent / 100.)
}

fn mix_channels(
    first: Hsla,
    percent: f32,
    second: Hsla,
    decode: impl Fn(Rgba) -> [f32; 3],
    encode: impl Fn([f32; 3]) -> [f32; 3],
) -> Hsla {
    let share = percent / 100.;
    let (first, second) = (Rgba::from(first), Rgba::from(second));
    let first_weight = first.a * share;
    let second_weight = second.a * (1. - share);
    let alpha = first_weight + second_weight;
    if alpha == 0. {
        return gpui::transparent_black();
    }
    let (left, right) = (decode(first), decode(second));
    let blended = std::array::from_fn(|index| {
        (left[index] * first_weight + right[index] * second_weight) / alpha
    });
    let [r, g, b] = encode(blended).map(|channel| channel.clamp(0., 1.));
    from_channels([r, g, b, alpha])
}

fn to_linear(channel: f32) -> f32 {
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

fn from_linear(channel: f32) -> f32 {
    if channel <= 0.003_130_8 {
        channel * 12.92
    } else {
        1.055 * channel.powf(1. / 2.4) - 0.055
    }
}

fn to_oklab(color: Rgba) -> [f32; 3] {
    let [r, g, b] = [color.r, color.g, color.b].map(to_linear);
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

fn from_oklab([lightness, a, b]: [f32; 3]) -> [f32; 3] {
    let l = (lightness + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m = (lightness - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s = (lightness - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
    .map(from_linear)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(left: Hsla, right: Hsla) -> bool {
        let (left, right) = (Rgba::from(left), Rgba::from(right));
        [
            left.r - right.r,
            left.g - right.g,
            left.b - right.b,
            left.a - right.a,
        ]
        .iter()
        .all(|difference| difference.abs() < 0.003)
    }

    #[test]
    fn mixes_like_css_color_mix() {
        let half = mix(hex(0xff0000), 50., hex(0x0000ff));
        assert!(close(half, from_channels([0.5, 0., 0.5, 1.])));
        let faded = mix(hex(0x336699), 25., gpui::transparent_black());
        assert!(close(faded, hex(0x336699).opacity(0.25)));
    }

    #[test]
    fn a_color_survives_the_trip_through_oklch() {
        let color = hex(0x336699);
        assert!(close(oklch(to_oklch(color)), color));
        assert!(close(oklch([1., 0., 0.]), hex(0xffffff)));
    }

    #[test]
    fn parses_short_and_long_hex() {
        assert_eq!(parse_hex("#abc"), parse_hex("#AABBCC"));
        assert_eq!(parse_hex("abc"), None);
        assert_eq!(parse_hex("#12345"), None);
    }
}

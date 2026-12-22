use super::custom::{CustomTheme, CustomThemeColors};
use crate::string_enum::string_enum;

string_enum! {
    pub enum Appearance {
        Light => "light",
        Dark => "dark",
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba {
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub alpha: f32,
}

impl Rgba {
    pub fn from_hex(hex: &str) -> Option<Self> {
        let value = u32::from_str_radix(hex.strip_prefix('#')?, 16).ok()?;
        let channel = |shift: u32| ((value >> shift) & 0xff) as f32 / 255.0;
        (hex.len() == 7).then(|| Self {
            red: channel(16),
            green: channel(8),
            blue: channel(0),
            alpha: 1.0,
        })
    }

    pub fn fade(self, percent: f32) -> Self {
        Self {
            alpha: self.alpha * percent / 100.0,
            ..self
        }
    }

    pub fn mix(self, percent: f32, into: Self) -> Self {
        let share = percent / 100.0;
        let blend = |own: f32, other: f32| own * share + other * (1.0 - share);
        Self {
            red: blend(self.red, into.red),
            green: blend(self.green, into.green),
            blue: blend(self.blue, into.blue),
            alpha: blend(self.alpha, into.alpha),
        }
    }

    pub fn mix_oklab(self, percent: f32, into: Self) -> Self {
        let share = percent / 100.0;
        let (own, other) = (self.to_oklab(), into.to_oklab());
        let blended: [f32; 3] =
            std::array::from_fn(|index| own[index] * share + other[index] * (1.0 - share));
        Self::from_oklab(blended)
    }

    fn to_oklab(self) -> [f32; 3] {
        let [red, green, blue] = [self.red, self.green, self.blue].map(to_linear);
        let long = (0.412_221_46 * red + 0.536_332_55 * green + 0.051_445_995 * blue).cbrt();
        let medium = (0.211_903_5 * red + 0.680_699_5 * green + 0.107_396_96 * blue).cbrt();
        let short = (0.088_302_46 * red + 0.281_718_85 * green + 0.629_978_7 * blue).cbrt();
        [
            0.210_454_26 * long + 0.793_617_8 * medium - 0.004_072_047 * short,
            1.977_998_5 * long - 2.428_592_2 * medium + 0.450_593_7 * short,
            0.025_904_037 * long + 0.782_771_77 * medium - 0.808_675_77 * short,
        ]
    }

    fn from_oklab([lightness, a, b]: [f32; 3]) -> Self {
        let long = (lightness + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
        let medium = (lightness - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
        let short = (lightness - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
        let [red, green, blue] = [
            4.076_741_7 * long - 3.307_711_6 * medium + 0.230_969_94 * short,
            -1.268_438 * long + 2.609_757_4 * medium - 0.341_319_4 * short,
            -0.004_196_086 * long - 0.703_418_6 * medium + 1.707_614_7 * short,
        ]
        .map(from_linear);
        Self {
            red,
            green,
            blue,
            alpha: 1.0,
        }
    }
}

fn to_linear(channel: f32) -> f32 {
    if channel <= 0.040_45 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

fn from_linear(channel: f32) -> f32 {
    let encoded = if channel <= 0.003_130_8 {
        channel * 12.92
    } else {
        1.055 * channel.powf(1.0 / 2.4) - 0.055
    };
    encoded.clamp(0.0, 1.0)
}

pub fn custom_theme_variables(
    theme: &CustomTheme,
    appearance: Appearance,
) -> Option<Vec<(&'static str, Rgba)>> {
    let colors = match appearance {
        Appearance::Light => &theme.light,
        Appearance::Dark => &theme.dark,
    };
    let mut variables = surface_variables(colors, appearance)?;
    variables.extend(semantic_variables(colors)?);
    Some(variables)
}

fn surface_variables(
    colors: &CustomThemeColors,
    appearance: Appearance,
) -> Option<Vec<(&'static str, Rgba)>> {
    let selection_opacity = match appearance {
        Appearance::Light => 24.0,
        Appearance::Dark => 40.0,
    };
    let background = Rgba::from_hex(&colors.background)?;
    let surface = Rgba::from_hex(&colors.surface)?;
    let sidebar = Rgba::from_hex(&colors.sidebar)?;
    let elevated = Rgba::from_hex(&colors.elevated)?;
    let canvas = Rgba::from_hex(&colors.canvas)?;
    let foreground = Rgba::from_hex(&colors.foreground)?;
    let border = Rgba::from_hex(&colors.border)?;
    let accent = Rgba::from_hex(&colors.accent)?;
    let accent_hover = Rgba::from_hex(&colors.accent_hover)?;
    let link = Rgba::from_hex(&colors.link)?;
    let selection = Rgba::from_hex(&colors.selection)?;
    Some(vec![
        ("--bg-primary", background),
        ("--bg-secondary", surface),
        ("--bg-sidebar", sidebar),
        ("--bg-tertiary", elevated),
        ("--bg-canvas", canvas),
        ("--bg-hover", foreground.fade(8.0)),
        ("--bg-active", foreground.fade(14.0)),
        ("--interactive-hover", foreground.fade(8.0)),
        ("--text-primary", foreground),
        ("--text-secondary", foreground.mix(68.0, background)),
        ("--text-tertiary", foreground.mix(45.0, background)),
        ("--text-placeholder", foreground.mix(35.0, background)),
        ("--text-inverse", background),
        ("--text-accent", accent),
        ("--border-default", border),
        ("--border-light", border.fade(55.0)),
        ("--border-strong", border.mix(60.0, foreground)),
        ("--border-focus", accent.fade(45.0)),
        ("--interactive-accent", accent),
        ("--interactive-accent-hover", accent_hover),
        ("--accent-color", accent),
        ("--link-color", link),
        ("--text-selection", selection.fade(selection_opacity)),
        ("--selection-bg-muted", accent.fade(14.0)),
        ("--scrollbar-thumb", foreground.fade(16.0)),
        ("--scrollbar-thumb-hover", foreground.fade(28.0)),
        ("--glass-bg", background.fade(82.0)),
    ])
}

fn semantic_variables(colors: &CustomThemeColors) -> Option<Vec<(&'static str, Rgba)>> {
    let background = Rgba::from_hex(&colors.background)?;
    let success = Rgba::from_hex(&colors.success)?;
    let warning = Rgba::from_hex(&colors.warning)?;
    let info = Rgba::from_hex(&colors.info)?;
    let danger = Rgba::from_hex(&colors.danger)?;
    let red = Rgba::from_hex(&colors.palette.red)?;
    let orange = Rgba::from_hex(&colors.palette.orange)?;
    let yellow = Rgba::from_hex(&colors.palette.yellow)?;
    let green = Rgba::from_hex(&colors.palette.green)?;
    let cyan = Rgba::from_hex(&colors.palette.cyan)?;
    let blue = Rgba::from_hex(&colors.palette.blue)?;
    let purple = Rgba::from_hex(&colors.palette.purple)?;
    let gray = Rgba::from_hex(&colors.palette.gray)?;
    Some(vec![
        ("--palette-red", red),
        ("--palette-orange", orange),
        ("--palette-yellow", yellow),
        ("--palette-green", green),
        ("--palette-cyan", cyan),
        ("--palette-blue", blue),
        ("--palette-purple", purple),
        ("--palette-gray", gray),
        ("--text-error", danger),
        ("--feedback-error-bg", danger.mix(14.0, background)),
        ("--status-info-fg", info),
        ("--status-success-fg", success),
        ("--status-success-bg", success.fade(14.0)),
        ("--status-warning-fg", warning),
        ("--status-danger-fg", danger),
        ("--status-danger-bg", danger.fade(12.0)),
        ("--status-danger-border", danger.fade(36.0)),
        ("--callout-info", info),
        ("--callout-tip", success),
        ("--callout-warning", warning),
        ("--callout-error", danger),
        ("--ai-accent-chat", blue),
        ("--ai-accent-create", red),
        ("--glyph-inline-color-gray", gray),
        ("--glyph-inline-color-brown", orange.mix_oklab(58.0, gray)),
        ("--glyph-inline-color-orange", orange),
        ("--glyph-inline-color-yellow", yellow),
        ("--glyph-inline-color-green", green),
        ("--glyph-inline-color-blue", blue),
        ("--glyph-inline-color-purple", purple),
        ("--glyph-inline-color-red", red),
        ("--glyph-inline-highlight-yellow", warning.fade(24.0)),
        ("--glyph-inline-highlight-blue", info.fade(20.0)),
        ("--glyph-inline-highlight-green", success.fade(22.0)),
        ("--glyph-inline-highlight-red", danger.fade(18.0)),
    ])
}

#[cfg(test)]
mod tests {
    use super::super::custom::custom_theme_template;
    use super::*;

    #[test]
    fn derives_every_variable_from_the_template() {
        let variables = custom_theme_variables(&custom_theme_template(), Appearance::Dark).unwrap();
        let value = |name: &str| variables.iter().find(|(key, _)| *key == name).unwrap().1;
        assert_eq!(variables.len(), 62);
        assert_eq!(value("--bg-primary"), Rgba::from_hex("#212121").unwrap());
        assert_eq!(value("--bg-hover").alpha, 0.08);
        assert_eq!(value("--text-selection").alpha, 0.4);
        let secondary = value("--text-secondary").red * 255.0;
        assert!((secondary - (0xdc as f32 * 0.68 + 0x21 as f32 * 0.32)).abs() < 0.01);
    }

    #[test]
    fn oklab_mixing_keeps_the_ends() {
        let orange = Rgba::from_hex("#FB923C").unwrap();
        let gray = Rgba::from_hex("#A3A3A3").unwrap();
        for (percent, expected) in [(100.0, orange), (0.0, gray)] {
            let mixed = orange.mix_oklab(percent, gray);
            assert!((mixed.red - expected.red).abs() < 0.002);
            assert!((mixed.green - expected.green).abs() < 0.002);
            assert!((mixed.blue - expected.blue).abs() < 0.002);
        }
    }
}

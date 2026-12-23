use gpui::{BoxShadow, Hsla, Rgba};

use super::messages::Look;
use crate::{i18n::Language, theme::Theme};

const CSS_BLUR_PER_SIGMA: f32 = 2.;

fn color(color: Hsla) -> String {
    let Rgba { r, g, b, a } = color.into();
    let [r, g, b] = [r, g, b].map(|part| (part * 255.).round());
    format!("rgb({r} {g} {b} / {a})")
}

fn shadow(shadow: &BoxShadow) -> String {
    let blur = f32::from(shadow.blur_radius) * CSS_BLUR_PER_SIGMA;
    let (x, y) = (f32::from(shadow.offset.x), f32::from(shadow.offset.y));
    let spread = f32::from(shadow.spread_radius);
    format!("{x}px {y}px {blur}px {spread}px {}", color(shadow.color))
}

pub fn look_of(theme: &Theme) -> Look {
    let colors = &theme.colors;
    let shadows: Vec<String> = theme.overlay_shadow().iter().map(shadow).collect();
    let font = serde_json::json!(theme.fonts.ui.as_ref());
    let variables = [
        ("bg-primary", color(colors.bg_primary)),
        ("bg-hover", color(colors.bg_hover)),
        ("bg-active", color(colors.bg_active)),
        ("text-primary", color(colors.text_primary)),
        ("text-secondary", color(colors.text_secondary)),
        ("text-quaternary", color(colors.text_quaternary)),
        ("scrollbar-thumb", color(colors.scrollbar_thumb)),
        ("border-default", color(colors.border_default)),
        ("interactive-accent", color(colors.interactive_accent)),
        (
            "interactive-accent-hover",
            color(colors.interactive_accent_hover),
        ),
        ("shadow-overlay", shadows.join(", ")),
        ("radius-md", format!("{}px", f32::from(theme.radius.md))),
        ("rem", format!("{}px", f32::from(theme.scale.rem))),
        ("font-sans", format!("{font}, -apple-system, sans-serif")),
    ];
    Look {
        dark: theme.is_dark(),
        variables: variables
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    }
}

pub fn page_language(language: Language) -> &'static str {
    match language {
        Language::English => "en",
        Language::Spanish => "es-ES",
        Language::Japanese => "ja-JP",
        Language::German => "de-DE",
        Language::French => "fr-FR",
        Language::Korean => "ko-KR",
        Language::BrazilianPortuguese => "pt-BR",
        Language::Polish => "pl-PL",
    }
}

#[cfg(test)]
mod tests {
    use gpui::{hsla, point, px};

    use super::*;

    #[test]
    fn colours_and_shadows_become_css() {
        assert_eq!(color(hsla(0., 1., 0.5, 0.5)), "rgb(255 0 0 / 0.5)");
        let sample = BoxShadow {
            color: hsla(0., 0., 0., 0.13),
            offset: point(px(0.), px(12.)),
            blur_radius: px(16.),
            spread_radius: px(0.),
            inset: false,
        };
        assert_eq!(shadow(&sample), "0px 12px 32px 0px rgb(0 0 0 / 0.13)");
    }
}

use gpui::{Hsla, Rgba, SharedString};
use mermaid::{Colors, Host, Options, text::Style};

use super::{Drawing, MeasuredFont, font_for};
use crate::{
    t,
    theme::{TextColor, Theme, color::mix},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    background: Hsla,
    text: Hsla,
    muted: Hsla,
    line: Hsla,
    surface: Hsla,
    surface_alt: Hsla,
    border: Hsla,
    accent: Hsla,
    critical: Hsla,
    series: [Hsla; 8],
    sans: SharedString,
    mono: SharedString,
}

impl Palette {
    pub fn of(theme: &Theme) -> Self {
        let colors = &theme.colors;
        let over = |share| mix(colors.text_primary, share, colors.bg_primary);
        let series = [
            TextColor::Blue,
            TextColor::Orange,
            TextColor::Green,
            TextColor::Red,
            TextColor::Purple,
            TextColor::Yellow,
            TextColor::Brown,
            TextColor::Gray,
        ];
        Self {
            background: colors.bg_inset,
            text: colors.text_primary,
            muted: colors.text_secondary,
            line: over(70.),
            surface: over(6.),
            surface_alt: over(10.),
            border: colors.border_default,
            accent: colors.interactive_accent,
            critical: colors.status_danger_fg,
            series: series.map(|color| color.resolve(theme)),
            sans: theme.fonts.ui.clone(),
            mono: theme.fonts.mono.clone(),
        }
    }

    pub fn ink(&self) -> Hsla {
        self.text
    }

    fn colors(&self) -> Colors {
        let solid = |color: Hsla| {
            let color = Rgba::from(self.background.blend(color));
            [color.r, color.g, color.b, color.a]
                .map(|channel| (channel * 255.).round().clamp(0., 255.) as u8)
        };
        Colors {
            bg: solid(self.background),
            fg: solid(self.text),
            muted: solid(self.muted),
            line: solid(self.line),
            surface: solid(self.surface),
            surface_alt: solid(self.surface_alt),
            border: solid(self.border),
            accent: solid(self.accent),
            critical: solid(self.critical),
            series: self.series.map(solid),
        }
    }
}

struct Letters {
    faces: [Option<MeasuredFont>; 8],
}

impl Letters {
    fn of(palette: &Palette) -> Self {
        let faces = std::array::from_fn(|style| {
            let style = style as u8;
            let family = if style & Style::MONO != 0 {
                &palette.mono
            } else {
                &palette.sans
            };
            font_for(family, style & Style::BOLD != 0, style & Style::ITALIC != 0)
        });
        Self { faces }
    }
}

impl Host for Letters {
    fn width(&self, text: &str, size: f64, style: u8) -> f64 {
        self.faces[usize::from(style & 7)]
            .as_ref()
            .and_then(|face| face.width(text, size))
            .unwrap_or_else(|| mermaid::Metrics.width(text, size, style))
    }
}

pub fn draw(source: &str, palette: &Palette) -> Result<Drawing, String> {
    if source.trim().is_empty() {
        return Err(t!("editor:codeBlock.mermaidEmpty").into());
    }
    let options = Options {
        font_family: Some(palette.sans.to_string()),
        font_family_mono: Some(palette.mono.to_string()),
        responsive: Some(false),
        links: false,
        images: false,
        colors: Some(palette.colors()),
        ..Options::default()
    };
    let drawn =
        mermaid::render(source.trim(), &options, &Letters::of(palette)).map_err(|error| {
            let message = error.message.trim();
            if message.is_empty() {
                return t!("editor:codeBlock.mermaidRenderFailed").to_string();
            }
            if error.line == 0 || message.contains(&format!("line {}", error.line)) {
                return message.to_owned();
            }
            let place = t!(
                "editor:codeBlock.mermaidErrorLocation",
                line = error.line,
                column = error.column
            );
            format!("{place}: {message}")
        })?;
    Drawing::lettered(&drawn.svg, palette.text, &palette.sans)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Appearance, AppearanceSettings};

    fn palette() -> Palette {
        Palette::of(&Theme::resolve(
            AppearanceSettings::default(),
            Appearance::Light,
            1440.,
        ))
    }

    #[test]
    fn diagrams_are_drawn_without_a_browser() {
        for source in [
            "flowchart LR\n A[Start] --> B{Ready?}\n B -->|yes| C(Done)",
            "sequenceDiagram\n Ada->>Bob: Hi\n Bob-->>Ada: Hello",
            "pie title Pets\n \"Dogs\" : 3\n \"Cats\" : 2",
            "gantt\n title Plan\n section A\n Work :a1, 2026-01-01, 3d",
            "classDiagram\n Animal <|-- Duck",
            "stateDiagram-v2\n [*] --> Still",
            "erDiagram\n USER ||--o{ ORDER : places",
            "mindmap\n root\n  One\n  Two",
        ] {
            let drawing = draw(source, &palette()).unwrap_or_else(|error| {
                panic!("{source}: {error}");
            });
            assert!(drawing.size().width > 40., "{source}");
            assert!(drawing.paint(1.).is_ok());
        }
    }

    #[test]
    fn a_mistake_names_its_place() {
        let error = draw("flowchart LR\n A --> [", &palette()).err().unwrap();
        assert!(error.to_lowercase().contains("line 2"), "{error}");
        assert!(draw("  ", &palette()).is_err());
        assert!(draw("notADiagram\n x", &palette()).is_err());
    }
}

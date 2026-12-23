use gpui::{FontWeight, Hsla, Pixels, px};
use markraft_gpui::{SpanFill, SpanLook, TextLook};

use super::marks::RawMark;
use crate::{
    editor::present::callout_accent,
    theme::{
        Theme,
        color::{fade, mix},
    },
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layer {
    pub text: TextLook,
    pub fill: Option<Fill>,
    pub underline: Option<Hsla>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fill {
    pub color: Hsla,
    pub edge: Option<Hsla>,
    pub radius: Pixels,
    pub reach: Pixels,
    pub inset: Pixels,
}

impl Layer {
    fn ink(color: Hsla) -> Self {
        Self {
            text: TextLook {
                color: Some(color),
                ..TextLook::default()
            },
            ..Self::default()
        }
    }

    pub fn marked(color: Hsla) -> Self {
        Self::default().filled(Fill {
            color,
            edge: None,
            radius: px(0.),
            reach: px(0.),
            inset: px(0.),
        })
    }

    fn mono(mut self, theme: &Theme) -> Self {
        self.text.family = Some(theme.fonts.mono.clone());
        self
    }

    fn weight(mut self, weight: FontWeight) -> Self {
        self.text.weight = Some(weight);
        self
    }

    fn underlined(mut self, color: Hsla) -> Self {
        self.underline = Some(color);
        self
    }

    fn filled(mut self, fill: Fill) -> Self {
        self.fill = Some(fill);
        self
    }

    pub fn over(mut self, base: &Self) -> Self {
        let below = &base.text;
        let text = &mut self.text;
        text.family = text.family.take().or_else(|| below.family.clone());
        text.weight = text.weight.or(below.weight);
        text.color = text.color.or(below.color);
        text.strike = text.strike.or(below.strike);
        text.italic |= below.italic;
        self.fill = self.fill.or(base.fill);
        self.underline = self.underline.or(base.underline);
        self
    }

    pub fn span(self, starts: bool, ends: bool) -> SpanLook {
        SpanLook::Text {
            text: self.text,
            fill: self.fill.map(|fill| SpanFill {
                color: fill.color,
                edge: fill.edge,
                radius: fill.radius,
                reach: fill.reach,
                starts,
                ends,
                inset: fill.inset,
            }),
            underline: self.underline,
        }
    }
}

pub fn layer(mark: RawMark, theme: &Theme) -> Layer {
    let colors = &theme.colors;
    let accent = colors.interactive_accent;
    let quiet = fade(colors.text_tertiary, 74.);
    let link = || Layer::ink(accent).underlined(mix(accent, 42., colors.bg_primary));
    let pill = |color, edge| Fill {
        color,
        edge,
        radius: theme.radius.sm,
        reach: px(3.),
        inset: px(3.),
    };
    match mark {
        RawMark::Syntax => Layer::ink(quiet).mono(theme).weight(FontWeight::NORMAL),
        RawMark::Fence => Layer::ink(fade(colors.text_tertiary, 76.)).mono(theme),
        RawMark::HeadingMark(level) => {
            let ink = if level < 3 {
                mix(colors.text_primary, 90., accent)
            } else {
                quiet
            };
            Layer::ink(ink).mono(theme).weight(FontWeight::NORMAL)
        }
        RawMark::Task(done) => {
            let (ink, tint, edge) = if done {
                (
                    accent,
                    mix(accent, 13., colors.bg_secondary),
                    fade(accent, 28.),
                )
            } else {
                let fill = mix(colors.bg_secondary, 84., colors.bg_primary);
                (colors.text_secondary, fill, fade(colors.text_tertiary, 42.))
            };
            Layer::ink(ink)
                .mono(theme)
                .weight(FontWeight::MEDIUM)
                .filled(Fill {
                    radius: px(4.),
                    ..pill(tint, Some(edge))
                })
        }
        RawMark::DoneText => {
            let ink = fade(colors.text_secondary, 78.);
            let mut done = Layer::ink(ink);
            done.text.strike = Some(ink);
            done
        }
        RawMark::Strong => Layer::ink(colors.text_primary).weight(FontWeight::SEMIBOLD),
        RawMark::Emphasis => {
            let mut emphasis = Layer::default();
            emphasis.text.italic = true;
            emphasis
        }
        RawMark::Strike => {
            let mut struck = Layer::default();
            struck.text.strike = Some(mix(colors.text_primary, 62., colors.bg_primary));
            struck
        }
        RawMark::Code => Layer::default().mono(theme).filled(pill(
            mix(colors.bg_secondary, 82., colors.bg_primary),
            Some(fade(colors.border_light, 68.)),
        )),
        RawMark::Math => Layer::ink(mix(accent, 72., colors.text_primary)).mono(theme),
        RawMark::Link => link(),
        RawMark::BareLink => link().mono(theme),
        RawMark::Address => Layer::ink(mix(accent, 70., colors.text_secondary)).mono(theme),
        RawMark::Wiki { embed: false } => link(),
        RawMark::Wiki { embed: true } => Layer::ink(mix(accent, 84., colors.text_primary))
            .underlined(mix(accent, 42., colors.bg_primary)),
        RawMark::Tag => Layer::ink(mix(accent, 72., colors.text_primary))
            .weight(FontWeight::SEMIBOLD)
            .filled(pill(mix(accent, 8., colors.bg_secondary), None)),
        RawMark::Highlight => Layer::default().filled(Fill {
            color: fade(colors.callout_warning, 22.),
            edge: None,
            radius: px(3.),
            reach: px(1.),
            inset: px(2.),
        }),
        RawMark::Comment => {
            let mut comment = Layer::ink(fade(colors.text_tertiary, 60.));
            comment.text.italic = true;
            comment
        }
        RawMark::Footnote | RawMark::BlockId => {
            Layer::ink(mix(accent, 58., colors.text_tertiary)).mono(theme)
        }
        RawMark::CalloutMark(kind) => {
            let ink = mix(callout_accent(kind, theme), 78., colors.text_primary);
            Layer::ink(ink).mono(theme).weight(FontWeight::SEMIBOLD)
        }
        RawMark::Pipe => Layer::ink(quiet).mono(theme).weight(FontWeight::NORMAL),
        RawMark::Key => {
            Layer::ink(mix(accent, 62., colors.text_primary)).weight(FontWeight::MEDIUM)
        }
        RawMark::Value => Layer::ink(mix(colors.text_secondary, 92., colors.text_primary)),
        RawMark::KeyMark => {
            Layer::ink(mix(accent, 52., colors.text_tertiary)).weight(FontWeight::SEMIBOLD)
        }
    }
}

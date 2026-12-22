use gpui::{FontWeight, Hsla, Pixels, SharedString, px};
use markraft_core::{Node, kind::DocTypes, projection::Line};
use markraft_gpui::{Chip, Span, SpanFill, SpanLook, TextLook};

use super::tokens::{TokenKind, split_tag, tokens_in};
use crate::{
    assets::IconName,
    theme::{
        TagTone, Theme,
        color::{fade, mix},
    },
};

const PICTURES: [&str; 11] = [
    "png", "jpg", "jpeg", "gif", "webp", "svg", "avif", "bmp", "ico", "tif", "tiff",
];
const TAG_PADDING: Pixels = px(6.);

pub struct InlineRules<'a> {
    pub theme: &'a Theme,
    pub types: &'a DocTypes,
    pub people: bool,
}

pub struct LineText<'a> {
    pub line: &'a Line,
    pub text: &'a str,
    pub size: Pixels,
}

fn attr<'a>(node: &'a Node, name: &str) -> &'a str {
    let value = node.attrs().get(name).and_then(|value| value.as_str());
    value.unwrap_or_default().trim()
}

impl InlineRules<'_> {
    pub fn spans(
        &self,
        source: &LineText<'_>,
        touched: impl Fn(usize, usize) -> bool,
    ) -> Vec<Span> {
        let mut spans = self.footnotes(source);
        let covered = self.verbatim_runs(source.line);
        for token in tokens_in(source.text, self.people) {
            let from = source.text[..token.bytes.start].chars().count();
            let to = from + source.text[token.bytes.clone()].chars().count();
            let hidden = covered.iter().any(|run| run.start < to && from < run.end);
            if hidden
                || spans
                    .iter()
                    .any(|span| span.range.start < to && from < span.range.end)
            {
                continue;
            }
            let text = &source.text[token.bytes];
            let editing = touched(from, to);
            spans.extend(match token.kind {
                TokenKind::Tag => self.tag(text, from, to, source.size, editing),
                TokenKind::Person => vec![Span {
                    range: from..to,
                    look: self.person(),
                }],
            });
        }
        spans.sort_by_key(|span| span.range.start);
        spans
    }

    fn verbatim_runs(&self, line: &Line) -> Vec<std::ops::Range<usize>> {
        line.runs()
            .iter()
            .filter(|run| {
                let has = |ty: Option<_>| ty.is_some_and(|ty| run.marks.contains_type(ty));
                has(self.types.code) || has(self.types.math) || has(self.types.footnote_reference)
            })
            .map(|run| run.char_from..run.char_to)
            .collect()
    }

    fn footnotes(&self, source: &LineText<'_>) -> Vec<Span> {
        let Some(ty) = self.types.footnote_reference else {
            return Vec::new();
        };
        let mut ranges: Vec<std::ops::Range<usize>> = Vec::new();
        for run in source.line.runs() {
            if !run.marks.contains_type(ty) {
                continue;
            }
            match ranges.last_mut() {
                Some(last) if last.end == run.char_from => last.end = run.char_to,
                _ => ranges.push(run.char_from..run.char_to),
            }
        }
        ranges
            .into_iter()
            .map(|range| {
                let text: String = (source.text.chars())
                    .skip(range.start)
                    .take(range.len())
                    .collect();
                Span {
                    look: SpanLook::Chip(Box::new(self.footnote(&text, source.size))),
                    range,
                }
            })
            .collect()
    }

    fn footnote(&self, text: &str, size: Pixels) -> Chip {
        Chip {
            text: text.to_owned().into(),
            size: Some(size * 0.75),
            weight: Some(FontWeight::SEMIBOLD),
            color: Some(self.theme.colors.interactive_accent),
            padding: px(1.),
            lift: size * 0.33,
            ..Chip::default()
        }
    }

    fn person(&self) -> SpanLook {
        let colors = &self.theme.colors;
        SpanLook::Text {
            text: TextLook {
                color: Some(colors.pill_contrast_fg),
                weight: Some(FontWeight::MEDIUM),
                ..TextLook::default()
            },
            fill: Some(SpanFill {
                color: fade(colors.interactive_accent, 8.),
                edge: None,
                radius: self.theme.radius.sm,
                reach: px(2.),
                starts: true,
                ends: true,
                inset: px(3.),
            }),
            underline: None,
        }
    }

    fn tag(&self, text: &str, from: usize, to: usize, size: Pixels, editing: bool) -> Vec<Span> {
        let tone = TagTone::for_name(text).resolve(self.theme);
        let (folder, leaf) = split_tag(text);
        let mut parts: Vec<(SharedString, Hsla, FontWeight)> = Vec::new();
        parts.push(("#".into(), tone.ink_quiet, FontWeight::NORMAL));
        for piece in folder.split_inclusive('/') {
            let name = piece.trim_end_matches('/');
            if !name.is_empty() {
                let ink = tone.ink_parent;
                parts.push((name.to_owned().into(), ink, FontWeight::MEDIUM));
            }
            if name.len() < piece.len() {
                parts.push(("/".into(), tone.ink_quiet, FontWeight::NORMAL));
            }
        }
        let height = (size * 1.42).round();
        if !editing {
            return vec![Span {
                range: from..to,
                look: SpanLook::Chip(Box::new(Chip {
                    lead: parts,
                    text: leaf.to_owned().into(),
                    weight: Some(FontWeight::MEDIUM),
                    color: Some(tone.ink),
                    background: Some(tone.fill),
                    border: Some(tone.edge),
                    radius: self.theme.radius.sm,
                    padding: TAG_PADDING,
                    height: Some(height),
                    ..Chip::default()
                })),
            }];
        }
        parts.push((leaf.to_owned().into(), tone.ink, FontWeight::MEDIUM));
        parts.retain(|(text, ..)| !text.is_empty());
        let mut at = from;
        let last = parts.len() - 1;
        let pieces = parts.into_iter().enumerate();
        pieces
            .map(|(index, (text, ink, weight))| {
                let start = at;
                at += text.chars().count();
                Span {
                    range: start..at,
                    look: SpanLook::Text {
                        text: TextLook {
                            color: Some(ink),
                            weight: Some(weight),
                            ..TextLook::default()
                        },
                        fill: Some(SpanFill {
                            color: tone.fill,
                            edge: Some(tone.edge),
                            radius: self.theme.radius.sm,
                            reach: px(3.),
                            starts: index == 0,
                            ends: index == last,
                            inset: px(2.),
                        }),
                        underline: None,
                    },
                }
            })
            .collect()
    }

    pub fn atom(&self, node: &Node, size: Pixels, resolved: impl Fn(&str) -> bool) -> Option<Chip> {
        let ty = Some(node.type_id());
        if ty == self.types.wiki_link {
            let embed = node.attrs().get("embed").and_then(|value| value.as_bool());
            let target = attr(node, "target");
            if embed == Some(true) && is_picture(target) {
                return None;
            }
            let alias = attr(node, "alias");
            let name = link_name(target);
            let label = if alias.is_empty() { &name } else { alias };
            return Some(self.wiki_link(label, size, resolved(target)));
        }
        if ty == self.types.raw_inline {
            let source = attr(node, "source");
            return (!is_break(source)).then(|| self.markup(source, size));
        }
        None
    }

    fn wiki_link(&self, label: &str, size: Pixels, resolved: bool) -> Chip {
        let colors = &self.theme.colors;
        let ink = if resolved {
            colors.interactive_accent
        } else {
            colors.text_tertiary
        };
        let share = if resolved { 45. } else { 42. };
        Chip {
            text: label.to_owned().into(),
            color: Some(ink),
            underline: Some(mix(colors.text_tertiary, share, colors.bg_primary)),
            icon: Some((IconName::WikiLinkFileIcon.path(), colors.text_tertiary)),
            suffix: Some((
                IconName::WikiLinkArrowIcon.path_with_stroke(1.75),
                fade(ink, 58.),
            )),
            icon_size: self.theme.scale.icon.sm,
            suffix_size: size * 0.72,
            gap: px(2.),
            ..Chip::default()
        }
    }

    pub fn markup(&self, source: &str, size: Pixels) -> Chip {
        Chip {
            text: source.replace('\n', " ").into(),
            family: Some(self.theme.fonts.mono.clone()),
            size: Some(size * 0.85),
            color: Some(self.theme.colors.text_tertiary),
            ..Chip::default()
        }
    }
}

pub fn link_name(target: &str) -> String {
    let (path, anchor) = match target.find('#') {
        Some(at) => target.split_at(at),
        None => (target, ""),
    };
    let name = path.rsplit('/').next().unwrap_or_default();
    let stem = name.len().checked_sub(3).filter(|at| {
        name.get(*at..)
            .is_some_and(|end| end.eq_ignore_ascii_case(".md"))
    });
    match stem.map_or(name, |at| &name[..at]) {
        "" => target.to_owned(),
        name => format!("{name}{anchor}"),
    }
}

pub fn is_picture(target: &str) -> bool {
    let path = target.split(['#', '|', '?']).next().unwrap_or_default();
    path.rsplit_once('.')
        .is_some_and(|(_, extension)| PICTURES.contains(&extension.to_ascii_lowercase().as_str()))
}

fn is_break(source: &str) -> bool {
    let tag: String = source
        .chars()
        .filter(|part| !part.is_whitespace())
        .collect();
    matches!(tag.to_ascii_lowercase().as_str(), "<br>" | "<br/>")
}

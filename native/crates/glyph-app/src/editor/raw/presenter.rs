use std::{
    cell::{Cell, Ref, RefCell},
    ops::Range,
    sync::Arc,
};

use gpui::{
    App, Bounds, Corners, Edges, Entity, FontWeight, Hsla, PaintQuad, Pixels, SharedString, Window,
    fill, point, px, quad, size,
};
use markraft_core::{
    Node,
    projection::{Line, Projection},
};
use markraft_gpui::{
    Chip, EditorView, LineLook, PlacedLine, Presenter, Scene, Span, SpanLook, TextLook, Widget,
};
use markraft_syntax::Tone;

use super::{
    look::{Layer, layer},
    marks::{Edge, RawLine, RawMark, RowPart},
    scan::Scan,
};
use crate::{
    editor::{
        present::{Metrics, callout_accent, code_color},
        vim::Painted,
    },
    theme::{
        Theme,
        color::{fade, mix},
    },
};

const HEADING_LEADING: [f32; 6] = [1.26, 1.3, 1.3, 1.3, 1.3, 1.3];
const NARROW_ROOM: Pixels = px(12.);
const BULLET: &str = "•";

pub struct RawPresenter {
    held: RefCell<Held>,
    revision: Cell<u64>,
}

struct Held {
    theme: Theme,
    metrics: Metrics,
    scan: Scan,
    projection: Option<Arc<Projection>>,
    selection: Range<usize>,
    vim: Painted,
}

impl RawPresenter {
    pub fn new(theme: Theme, metrics: Metrics) -> Self {
        Self {
            held: RefCell::new(Held {
                theme,
                metrics,
                scan: Scan::default(),
                projection: None,
                selection: usize::MAX..usize::MAX,
                vim: Painted::default(),
            }),
            revision: Cell::new(1),
        }
    }

    pub fn set_look(&self, theme: Theme, metrics: Metrics) {
        let mut held = self.held.borrow_mut();
        held.theme = theme;
        held.metrics = metrics;
        self.revision.set(self.revision.get() + 1);
    }

    pub fn paint_vim(&self, painted: Painted) {
        let mut held = self.held.borrow_mut();
        if held.vim != painted {
            held.vim = painted;
            self.revision.set(self.revision.get() + 1);
        }
    }

    pub fn scan(&self) -> Ref<'_, Scan> {
        Ref::map(self.held.borrow(), |held| &held.scan)
    }
}

impl Held {
    fn text(&self) -> &str {
        self.projection
            .as_ref()
            .map_or("", |projection| projection.plain_text())
    }

    fn touches(&self, bytes: &Range<usize>) -> bool {
        let Some(projection) = &self.projection else {
            return false;
        };
        let at = |byte: usize| {
            let index = projection
                .lines()
                .partition_point(|line| line.byte_range().start <= byte);
            let line = &projection.lines()[index.saturating_sub(1)];
            let own = line.byte_range();
            let text = &projection.plain_text()[own.start..byte.min(own.end).max(own.start)];
            line.from() + text.chars().count()
        };
        self.selection.start <= at(bytes.end) && self.selection.end >= at(bytes.start)
    }

    fn line(&self, index: usize) -> LineLook {
        let theme = &self.theme;
        let colors = &theme.colors;
        let metrics = &self.metrics;
        let size = metrics.size;
        let room = if metrics.narrow { NARROW_ROOM } else { px(0.) };
        let set = |size: Pixels, ratio: f32| TextLook {
            size: Some(size),
            line_height: Some(size * ratio),
            ..TextLook::default()
        };
        let mono = |text: TextLook| TextLook {
            family: Some(theme.fonts.mono.clone()),
            ..text
        };
        let ink = mix(colors.text_primary, 96., colors.text_secondary);
        let mut look = LineLook {
            indent: metrics.left + room,
            inset_right: metrics.right,
            text: TextLook {
                color: Some(ink),
                ..set(size, 1.68)
            },
            ..LineLook::default()
        };
        let (space, inset) = (px(8.), px(12.));
        let sides = |look: &mut LineLook, room: Pixels| {
            look.indent += room;
            look.inset_right += room;
        };
        match self.scan.lines.get(index).copied().unwrap_or_default() {
            RawLine::Text | RawLine::Rule => {}
            RawLine::Front(edge) => {
                sides(&mut look, space);
                look.text = mono(set(size * 0.78, 1.68));
                look.text.color = Some(colors.text_secondary);
                look.above = if edge.starts() { px(3.) } else { px(0.) };
                look.below = if edge.ends() { px(3.) } else { px(0.) };
            }
            RawLine::Heading(level) => {
                let own = metrics.headings[level].size;
                look.text = set(own, HEADING_LEADING[level]);
                look.text.weight = Some(FontWeight::SEMIBOLD);
                look.text.color = Some(match level {
                    0 => mix(colors.text_primary, 90., colors.interactive_accent),
                    1 => mix(colors.text_primary, 94., colors.interactive_accent),
                    5 => colors.text_secondary,
                    _ => ink,
                });
                look.above = if index == 0 { px(0.) } else { own * 0.78 };
                look.below = own * 0.22;
            }
            RawLine::Code { edge, .. } => {
                sides(&mut look, inset);
                look.text = mono(set(size * 0.9, 1.68));
                look.text.color = Some(ink);
                look.above = if edge.starts() { space } else { px(0.) };
                look.below = if edge.ends() { space } else { px(0.) };
            }
            RawLine::Quote { callout, edge } => {
                sides(&mut look, inset);
                look.text.color = Some(match callout {
                    Some(_) => colors.text_primary,
                    None => colors.text_secondary,
                });
                if callout.is_some() {
                    look.above = if edge.starts() { space } else { px(0.) };
                    look.below = if edge.ends() { space } else { px(0.) };
                    if edge.starts() {
                        look.text.weight = Some(FontWeight::SEMIBOLD);
                    }
                }
            }
            RawLine::Row { part, edge, .. } => {
                sides(&mut look, px(10.));
                look.text = mono(match part {
                    RowPart::Separator => set(size * 0.68, 1.2),
                    _ => set(size * 0.86, 1.66),
                });
                look.text.color = Some(match part {
                    RowPart::Header => mix(colors.text_primary, 94., colors.interactive_accent),
                    RowPart::Separator => fade(colors.text_tertiary, 52.),
                    RowPart::Body => ink,
                });
                if part == RowPart::Header {
                    look.text.weight = Some(FontWeight::SEMIBOLD);
                    (look.above, look.below) = (px(7.), px(5.));
                }
                if edge.ends() {
                    look.below = px(7.);
                }
            }
        }
        look
    }

    fn code_tones(&self, index: usize) -> Vec<(Range<usize>, Layer)> {
        let Some(RawLine::Code { block, .. }) = self.scan.lines.get(index) else {
            return Vec::new();
        };
        let Some(code) = self.scan.codes.get(*block) else {
            return Vec::new();
        };
        let own = self.scan.bytes_of(index, self.text());
        if code.language.is_empty() || index < code.first_line || own.start >= code.bytes.end {
            return Vec::new();
        }
        let lines = markraft_syntax::highlight(&self.text()[code.bytes.clone()], &code.language);
        let Some(tones) = lines.get(index - code.first_line) else {
            return Vec::new();
        };
        let mut at = own.start;
        tones
            .iter()
            .map(|span| {
                let bytes = at..at + span.len;
                at = bytes.end;
                let mut layer = Layer::default();
                layer.text.color = Some(self.tone(span.tone));
                layer.text.italic = span.tone.italic();
                (bytes, layer)
            })
            .collect()
    }

    fn vim_layers(&self, index: usize, own: &Range<usize>) -> Vec<(Range<usize>, Layer)> {
        let line = &self.text()[own.clone()];
        let byte = |column: usize| {
            let at = line.char_indices().nth(column).map(|(at, _)| at);
            own.start + at.unwrap_or(line.len())
        };
        let colors = &self.theme.colors;
        let parts = self.vim.parts.iter().filter(|(line, _)| *line == index);
        let parts =
            parts.map(|(_, columns)| (columns.clone(), fade(colors.interactive_accent, 28.)));
        let caret = self.vim.caret.filter(|caret| caret.line == index);
        let caret = caret.map(|caret| {
            let columns = caret.column..caret.column + 1;
            (columns, fade(colors.interactive_accent, 60.))
        });
        parts
            .chain(caret)
            .map(|(columns, color)| (byte(columns.start)..byte(columns.end), Layer::marked(color)))
            .filter(|(bytes, _)| !bytes.is_empty())
            .collect()
    }

    fn tone(&self, tone: Tone) -> Hsla {
        let colors = &self.theme.colors;
        match tone {
            Tone::Meta => mix(colors.palette_cyan, 55., colors.text_secondary),
            tone => code_color(tone, &self.theme),
        }
    }

    fn spans(&self, index: usize) -> Vec<Span> {
        let text = self.text();
        if index >= self.scan.lines.len() {
            return Vec::new();
        }
        let own = self.scan.bytes_of(index, text);
        let mut layers = self.code_tones(index);
        let marks = self.scan.marks_in(&own).iter();
        layers.extend(marks.map(|marked| (marked.bytes.clone(), layer(marked.mark, &self.theme))));
        layers.extend(self.vim_layers(index, &own));
        let hidden: Vec<(Range<usize>, bool)> = if self.metrics.settings.raw_live_preview {
            let quiet = self.scan.quiet_in(&own).iter();
            let quiet = quiet.filter(|quiet| !self.touches(&quiet.owner));
            quiet
                .map(|quiet| {
                    (
                        quiet.bytes.start..quiet.bytes.end.min(own.end),
                        quiet.bullet,
                    )
                })
                .collect()
        } else {
            Vec::new()
        };
        let mut edges: Vec<usize> = layers
            .iter()
            .map(|(bytes, _)| bytes)
            .chain(hidden.iter().map(|(bytes, _)| bytes))
            .flat_map(|bytes| [bytes.start, bytes.end])
            .filter(|at| own.contains(at) || *at == own.end)
            .collect();
        edges.sort_unstable();
        edges.dedup();
        let chars = |byte: usize| text[own.start..byte].chars().count();
        let mut spans: Vec<Span> = Vec::new();
        for pair in edges.windows(2) {
            let piece = pair[0]..pair[1];
            let covers =
                |bytes: &Range<usize>| bytes.start <= piece.start && piece.end <= bytes.end;
            let range = chars(piece.start)..chars(piece.end);
            if let Some((_, bullet)) = hidden.iter().find(|(bytes, _)| covers(bytes)) {
                let look = if *bullet {
                    SpanLook::Chip(Box::new(self.bullet()))
                } else {
                    SpanLook::Hidden
                };
                match spans.last_mut() {
                    Some(last) if last.range.end == range.start && last.look == look => {
                        last.range.end = range.end;
                    }
                    _ => spans.push(Span { range, look }),
                }
                continue;
            }
            let over: Vec<&(Range<usize>, Layer)> =
                layers.iter().filter(|(bytes, _)| covers(bytes)).collect();
            if over.is_empty() {
                continue;
            }
            let (starts, ends) = over.iter().filter(|(_, layer)| layer.fill.is_some()).fold(
                (false, false),
                |(starts, ends), (bytes, _)| {
                    (
                        starts || bytes.start == piece.start,
                        ends || bytes.end == piece.end,
                    )
                },
            );
            let look = over.iter().fold(Layer::default(), |base, (_, layer)| {
                layer.clone().over(&base)
            });
            spans.push(Span {
                range,
                look: look.span(starts, ends),
            });
        }
        spans
    }

    fn bullet(&self) -> Chip {
        Chip {
            text: SharedString::from(BULLET),
            color: Some(self.theme.colors.interactive_accent),
            weight: Some(FontWeight::SEMIBOLD),
            ..Chip::default()
        }
    }

    fn box_quad(&self, line: &PlacedLine, column: Bounds<Pixels>) -> Vec<PaintQuad> {
        let colors = &self.theme.colors;
        let left = column.left() + self.metrics.left;
        let width = column.size.width - self.metrics.left - self.metrics.right;
        let whole = Bounds::new(
            point(left, line.bounds.top()),
            size(width, line.bounds.size.height),
        );
        match self.scan.lines.get(line.index).copied().unwrap_or_default() {
            RawLine::Quote { callout, .. } => {
                let ink = match callout {
                    Some(kind) => callout_accent(kind, &self.theme),
                    None => mix(colors.interactive_accent, 44., colors.border_default),
                };
                vec![fill(
                    Bounds::new(whole.origin, size(px(3.), whole.size.height)),
                    ink,
                )]
            }
            RawLine::Rule if self.metrics.settings.raw_live_preview => {
                let bytes = self.scan.bytes_of(line.index, self.text());
                if self.touches(&bytes) {
                    return Vec::new();
                }
                let middle = whole.top() + whole.size.height / 2.;
                let rule = Bounds::new(point(left, middle), size(width, px(1.)));
                vec![fill(rule, colors.border_default)]
            }
            RawLine::Row {
                part,
                edge,
                letters,
            } => {
                let letter = self.metrics.size * 0.86 * 0.6;
                let mut bounds = whole;
                bounds.size.width = width.min(letter * letters as f32 + px(20.));
                vec![self.row_quad(bounds, part, edge)]
            }
            _ => Vec::new(),
        }
    }

    fn row_quad(&self, bounds: Bounds<Pixels>, part: RowPart, edge: Edge) -> PaintQuad {
        let colors = &self.theme.colors;
        let radius = self.theme.radius.lg;
        let corner = |on: bool| if on { radius } else { px(0.) };
        let line = |on: bool| if on { px(1.) } else { px(0.) };
        let border = match part {
            RowPart::Header => mix(colors.interactive_accent, 12., colors.border_light),
            _ if edge.ends() => fade(colors.border_light, 78.),
            _ => fade(colors.border_light, 55.),
        };
        quad(
            bounds,
            Corners {
                top_left: corner(edge.starts()),
                top_right: corner(edge.starts()),
                bottom_left: corner(edge.ends()),
                bottom_right: corner(edge.ends()),
            },
            gpui::transparent_black(),
            Edges {
                top: line(edge.starts()),
                right: px(1.),
                bottom: px(1.),
                left: px(1.),
            },
            border,
            gpui::BorderStyle::Solid,
        )
    }
}

impl Presenter for RawPresenter {
    fn revision(&self) -> u64 {
        self.revision.get()
    }

    fn sync(&self, scene: &Scene<'_>) {
        let mut held = self.held.borrow_mut();
        held.selection = scene.selection.clone();
        let same =
            (held.projection.as_ref()).is_some_and(|kept| Arc::ptr_eq(kept, scene.projection));
        if !same {
            held.scan = Scan::of(scene.projection.plain_text());
            held.projection = Some(scene.projection.clone());
        }
    }

    fn line(&self, index: usize) -> LineLook {
        self.held.borrow().line(index)
    }

    fn spans(&self, index: usize, _: &Line, _: &str) -> Vec<Span> {
        self.held.borrow().spans(index)
    }

    fn atom(&self, _: &Node) -> Option<Chip> {
        None
    }

    fn code_color(&self, _: Tone) -> Option<Hsla> {
        None
    }

    fn underlay(
        &self,
        lines: &[PlacedLine],
        column: Bounds<Pixels>,
        _: &mut Window,
    ) -> Vec<PaintQuad> {
        let held = self.held.borrow();
        lines
            .iter()
            .flat_map(|line| held.box_quad(line, column))
            .collect()
    }

    fn widgets(
        &self,
        _: &[PlacedLine],
        _: Bounds<Pixels>,
        _: &Entity<EditorView>,
        _: &mut Window,
        _: &mut App,
    ) -> Vec<Widget> {
        Vec::new()
    }
}

pub fn mark_under(
    scan: &Scan,
    byte: usize,
    line: &Range<usize>,
) -> Option<(RawMark, Range<usize>)> {
    let marks = scan.marks_in(line).iter().rev();
    let mut under = marks.filter(|marked| marked.bytes.start <= byte && byte < marked.bytes.end);
    under
        .find(|marked| {
            matches!(
                marked.mark,
                RawMark::Task(_)
                    | RawMark::Tag
                    | RawMark::Footnote
                    | RawMark::Wiki { .. }
                    | RawMark::Link
                    | RawMark::BareLink
            )
        })
        .map(|marked| (marked.mark, marked.bytes.clone()))
}

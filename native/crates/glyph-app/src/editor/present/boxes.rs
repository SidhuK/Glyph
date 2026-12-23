use gpui::{
    BorderStyle, Bounds, Corners, Edges, Hsla, PaintQuad, Pixels, fill, point, px, quad, size,
    transparent_black,
};
use markraft_gpui::PlacedLine;

use super::lines::tint_ink;
use super::{
    blocks::{BlockKind, CalloutKind},
    facts::Facts,
    flow::{Flow, FlowLine, Level},
    look::quote_fill,
};
use crate::theme::{
    Theme,
    color::{fade, mix},
};

const OVERSHOOT: Pixels = px(48.);

#[derive(Clone, Copy)]
struct Skin {
    fill: Hsla,
    edge: Option<Hsla>,
    radius: Pixels,
}

pub fn callout_accent(kind: CalloutKind, theme: &Theme) -> Hsla {
    let colors = &theme.colors;
    match kind {
        CalloutKind::Note => mix(colors.interactive_accent, 85., colors.text_primary),
        CalloutKind::Info => colors.callout_info,
        CalloutKind::Tip | CalloutKind::Success => colors.callout_tip,
        CalloutKind::Warning => colors.callout_warning,
        CalloutKind::Error => colors.callout_error,
        CalloutKind::Other => colors.interactive_accent,
    }
}

fn skin(kind: BlockKind, theme: &Theme) -> Option<Skin> {
    let colors = &theme.colors;
    match kind {
        BlockKind::Quote => Some(Skin {
            fill: quote_fill(theme),
            edge: None,
            radius: theme.radius.lg,
        }),
        BlockKind::Callout(kind) => {
            let accent = callout_accent(kind, theme);
            let tint = if theme.is_dark() { 11. } else { 7. };
            Some(Skin {
                fill: mix(accent, tint, colors.bg_primary),
                edge: Some(fade(accent, 16.)),
                radius: theme.radius.lg,
            })
        }
        BlockKind::Code => Some(Skin {
            fill: colors.bg_inset,
            edge: None,
            radius: theme.radius.lg,
        }),
        BlockKind::Math => Some(Skin {
            fill: fade(colors.bg_secondary, 48.),
            edge: None,
            radius: theme.radius.md,
        }),
        BlockKind::Details | BlockKind::WholeDetails => Some(Skin {
            fill: mix(colors.bg_secondary, 68., colors.bg_primary),
            edge: Some(fade(colors.border_light, 72.)),
            radius: theme.radius.lg,
        }),
        _ => None,
    }
}

fn panel(bounds: Bounds<Pixels>, skin: Skin) -> PaintQuad {
    let width = if skin.edge.is_some() { px(1.) } else { px(0.) };
    quad(
        bounds,
        Corners::all(skin.radius),
        skin.fill,
        Edges::all(width),
        skin.edge.unwrap_or(transparent_black()),
        BorderStyle::Solid,
    )
}

struct Open {
    depth: usize,
    skin: Skin,
    left: Pixels,
    right: Pixels,
    top: Pixels,
}

pub fn block_boxes(lines: &[PlacedLine], column: Bounds<Pixels>, facts: &Facts) -> Vec<PaintQuad> {
    let (flow, theme) = (&facts.flow, &facts.theme);
    let mut quads: Vec<PaintQuad> = Vec::new();
    let mut open: Vec<(Open, usize)> = Vec::new();
    let mut bottom = column.top();
    let close = |open: Open, slot: usize, bottom: Pixels, quads: &mut Vec<PaintQuad>| {
        let bounds = Bounds::from_corners(
            point(column.left() + open.left, open.top),
            point(column.right() - open.right, bottom),
        );
        quads[slot] = panel(bounds, open.skin);
    };
    for line in lines {
        let Some(placed) = flow.get(line.index) else {
            continue;
        };
        for (depth, level) in placed.levels.iter().enumerate() {
            if level.kind == BlockKind::Code && facts.preview(line.index).is_some() {
                continue;
            }
            let Some(skin) = skin(level.kind, theme) else {
                continue;
            };
            let known = open.iter().any(|(box_, _)| box_.depth == depth);
            if known && level.top.is_none() {
                continue;
            }
            while let Some((held, slot)) = open.pop_if(|(box_, _)| box_.depth >= depth) {
                close(held, slot, bottom, &mut quads);
            }
            let top = match level.top {
                Some(top) => line.bounds.top() + top,
                None => line.bounds.top() - OVERSHOOT,
            };
            quads.push(fill(Bounds::default(), transparent_black()));
            open.push((
                Open {
                    depth,
                    skin,
                    left: level.left,
                    right: level.right,
                    top,
                },
                quads.len() - 1,
            ));
        }
        for (depth, level) in placed.levels.iter().enumerate().rev() {
            let Some(below) = level.bottom else {
                continue;
            };
            while let Some((held, slot)) = open.pop_if(|(box_, _)| box_.depth >= depth) {
                close(held, slot, line.text.bottom() + below, &mut quads);
            }
        }
        bottom = line.bounds.bottom();
    }
    while let Some((held, slot)) = open.pop() {
        close(held, slot, bottom + OVERSHOOT, &mut quads);
    }
    quads
}

pub fn item_level(line: &FlowLine) -> Option<(usize, &Level)> {
    let mut found = None;
    for (depth, level) in line.levels.iter().enumerate().rev() {
        if level.kind.is_item() {
            found = Some((depth, level));
            break;
        }
        if level.index != 0 {
            return None;
        }
    }
    found.filter(|(depth, _)| *depth + 1 < line.levels.len())
}

pub fn bullets(
    lines: &[PlacedLine],
    column: Bounds<Pixels>,
    flow: &Flow,
    theme: &Theme,
) -> Vec<PaintQuad> {
    lines
        .iter()
        .filter_map(|line| {
            let placed = flow.get(line.index)?;
            let (depth, item) = item_level(placed)?;
            let list = placed.levels.get(depth.checked_sub(1)?)?;
            if item.kind != BlockKind::Item || list.kind != BlockKind::Bullets {
                return None;
            }
            let ink = tint_ink(theme, placed.tint);
            let nesting = placed.levels[..depth]
                .iter()
                .filter(|level| level.kind == BlockKind::Bullets)
                .count();
            let side = (item.size * 0.36).round();
            let center = point(
                column.left() + item.text_left - item.size * 0.9,
                line.first_row + line.line_height / 2.,
            );
            let bounds = Bounds::new(center - point(side / 2., side / 2.), size(side, side));
            Some(match nesting {
                1 => fill(bounds, ink).corner_radii(side / 2.),
                2 => quad(
                    bounds,
                    side / 2.,
                    transparent_black(),
                    px(1.),
                    ink,
                    BorderStyle::Solid,
                ),
                _ => fill(bounds, ink),
            })
        })
        .collect()
}

pub fn rules(
    lines: &[PlacedLine],
    column: Bounds<Pixels>,
    flow: &Flow,
    theme: &Theme,
) -> Vec<PaintQuad> {
    lines
        .iter()
        .filter_map(|line| {
            let own = flow.get(line.index)?.own();
            (own.kind == BlockKind::Rule).then(|| {
                let bounds = Bounds::from_corners(
                    point(column.left() + own.left, line.text.top()),
                    point(column.right() - own.right, line.text.top() + px(1.)),
                );
                fill(bounds, theme.colors.border_light)
            })
        })
        .collect()
}

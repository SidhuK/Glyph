use gpui::{Bounds, Corners, Edges, PaintQuad, Pixels, fill, point, px, quad, size};
use markraft_gpui::PlacedLine;

use super::{
    marks::{Edge, RawLine, RowPart},
    presenter::Held,
};
use crate::{
    editor::present::callout_accent,
    theme::color::{fade, mix},
};

impl Held {
    pub(super) fn box_quad(&self, line: &PlacedLine, column: Bounds<Pixels>) -> Vec<PaintQuad> {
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

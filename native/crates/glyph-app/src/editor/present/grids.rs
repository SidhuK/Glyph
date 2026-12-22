use gpui::{
    BorderStyle, Bounds, Corners, Edges, PaintQuad, Pixels, fill, point, px, quad, size,
    transparent_black,
};
use markraft_gpui::{PlacedCell, PlacedLine};

use super::look::quote_fill;
use crate::theme::{
    Theme,
    color::{fade, mix},
};

fn corners(cell: &PlacedCell, radius: Pixels) -> Corners<Pixels> {
    let (last_row, last_column) = (cell.row + 1 == cell.rows, cell.column + 1 == cell.columns);
    let round = |on: bool| if on { radius } else { px(0.) };
    Corners {
        top_left: round(cell.row == 0 && cell.column == 0),
        top_right: round(cell.row == 0 && last_column),
        bottom_left: round(last_row && cell.column == 0),
        bottom_right: round(last_row && last_column),
    }
}

pub fn tables(lines: &[PlacedLine], caret: Option<usize>, theme: &Theme) -> Vec<PaintQuad> {
    let colors = &theme.colors;
    let radius = theme.radius.lg - px(2.);
    let body = mix(
        colors.bg_primary,
        92.,
        mix(colors.bg_secondary, 34., colors.bg_primary),
    );
    let mut quads = Vec::new();
    let mut frames: Vec<(PlacedCell, Bounds<Pixels>, bool)> = Vec::new();
    for line in lines {
        let Some(cell) = line.cell else {
            continue;
        };
        let focused = caret.is_some_and(|caret| (line.from..=line.to).contains(&caret));
        match frames.last_mut() {
            Some((held, bounds, active)) if held.table == cell.table => {
                *bounds = bounds.union(&cell.bounds);
                *active |= focused;
            }
            _ => frames.push((cell, cell.bounds, focused)),
        }
        let ground = if cell.row == 0 { colors.bg_inset } else { body };
        let color = if focused {
            mix(colors.interactive_accent, 7., ground)
        } else {
            ground
        };
        let shape = corners(&cell, radius);
        quads.push(fill(cell.bounds, color).corner_radii(shape));
        let line_color = colors.border_light;
        if cell.column > 0 {
            let at = Bounds::new(cell.bounds.origin, size(px(1.), cell.bounds.size.height));
            quads.push(fill(at, line_color));
        }
        if cell.row > 0 {
            let at = Bounds::new(cell.bounds.origin, size(cell.bounds.size.width, px(1.)));
            quads.push(fill(at, line_color));
        }
        if focused {
            quads.push(quad(
                cell.bounds,
                shape,
                transparent_black(),
                Edges::all(px(1.)),
                fade(colors.interactive_accent, 34.),
                BorderStyle::Solid,
            ));
        }
    }
    for (_, bounds, active) in frames {
        let edge = if active {
            fade(colors.interactive_accent, 32.)
        } else {
            colors.border_light
        };
        quads.push(quad(
            bounds,
            Corners::all(radius),
            transparent_black(),
            Edges::all(px(1.)),
            edge,
            BorderStyle::Solid,
        ));
    }
    quads
}

pub fn embed_panel(bounds: Bounds<Pixels>, theme: &Theme) -> PaintQuad {
    quad(
        bounds,
        Corners::all(theme.radius.md),
        transparent_black(),
        Edges::all(px(1.)),
        theme.colors.border_light,
        BorderStyle::Solid,
    )
}

pub fn math_panel(
    line: &PlacedLine,
    column: Bounds<Pixels>,
    left: Pixels,
    right: Pixels,
    theme: &Theme,
) -> PaintQuad {
    let bounds = Bounds::from_corners(
        point(column.left() + left, line.text.top() - px(12.)),
        point(column.right() - right, line.text.bottom() + px(12.)),
    );
    fill(bounds, fade(quote_fill(theme), 48.)).corner_radii(theme.radius.md)
}

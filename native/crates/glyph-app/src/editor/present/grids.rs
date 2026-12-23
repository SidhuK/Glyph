use gpui::{
    BorderStyle, Bounds, Corners, Edges, PaintQuad, Pixels, fill, px, quad, size, transparent_black,
};
use markraft_gpui::{PlacedCell, PlacedLine};

use crate::theme::{Theme, color::mix};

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

pub fn tables(lines: &[PlacedLine], theme: &Theme) -> Vec<PaintQuad> {
    let colors = &theme.colors;
    let radius = theme.radius.lg - px(2.);
    let body = mix(
        colors.bg_primary,
        92.,
        mix(colors.bg_secondary, 34., colors.bg_primary),
    );
    let mut quads = Vec::new();
    let mut frames: Vec<(PlacedCell, Bounds<Pixels>)> = Vec::new();
    for line in lines {
        let Some(cell) = line.cell else {
            continue;
        };
        match frames.last_mut() {
            Some((held, bounds)) if held.table == cell.table => {
                *bounds = bounds.union(&cell.bounds);
            }
            _ => frames.push((cell, cell.bounds)),
        }
        let ground = if cell.row == 0 { colors.bg_inset } else { body };
        let shape = corners(&cell, radius);
        quads.push(fill(cell.bounds, ground).corner_radii(shape));
        let line_color = colors.border_light;
        if cell.column > 0 {
            let at = Bounds::new(cell.bounds.origin, size(px(1.), cell.bounds.size.height));
            quads.push(fill(at, line_color));
        }
        if cell.row > 0 {
            let at = Bounds::new(cell.bounds.origin, size(cell.bounds.size.width, px(1.)));
            quads.push(fill(at, line_color));
        }
    }
    for (_, bounds) in frames {
        quads.push(quad(
            bounds,
            Corners::all(radius),
            transparent_black(),
            Edges::all(px(1.)),
            colors.border_light,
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

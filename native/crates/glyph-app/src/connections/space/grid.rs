use gpui::{App, Bounds, IntoElement, Styled as _, canvas, fill, point, px, size};

use crate::theme::{ActiveTheme as _, color::fade};

const PITCH: f32 = 22.;
const RADIUS: f32 = 1.;
const INK: f32 = 70.;

pub fn dot_grid(cx: &App) -> impl IntoElement + use<> {
    let ink = fade(cx.theme().colors.border_strong, INK);
    let paint = move |bounds: Bounds<gpui::Pixels>, window: &mut gpui::Window| {
        let columns = (f32::from(bounds.size.width) / PITCH) as usize + 1;
        let rows = (f32::from(bounds.size.height) / PITCH) as usize + 1;
        for cell in 0..columns * rows {
            let (column, row) = (cell % columns, cell / columns);
            let at = point(px(column as f32 * PITCH), px(row as f32 * PITCH));
            let side = px(RADIUS * 2.);
            let dot = Bounds::centered_at(bounds.origin + at, size(side, side));
            window.paint_quad(fill(dot, ink).corner_radii(px(RADIUS)));
        }
    };
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| window.paint_layer(|window| paint(bounds, window)),
    )
    .absolute()
    .inset_0()
}

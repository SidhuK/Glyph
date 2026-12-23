use gpui::{Hsla, IntoElement, PathBuilder, Pixels, Styled as _, canvas, point, px};

use super::{stack::WIDTH, surface::RADIUS};

const FILLET: f32 = 10.;
const OVERLAP: f32 = 0.5;

pub(super) fn fits(tab: Pixels) -> bool {
    tab.as_f32() + 2. * (FILLET + RADIUS) <= WIDTH
}

pub(super) fn fillets(fill: Hsla, room: Pixels) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |tab, (), window, _| {
            let reach = FILLET.min(room.as_f32());
            let bottom = tab.bottom() + px(OVERLAP);
            for (edge, outward) in [(tab.left(), -1.), (tab.right(), 1.)] {
                let inner = edge - px(OVERLAP * outward);
                let (outer, corner) = (edge + px(reach * outward), point(edge, bottom));
                let mut path = PathBuilder::fill();
                path.move_to(point(inner, bottom - px(reach)));
                path.line_to(point(edge, bottom - px(reach)));
                path.curve_to(point(outer, bottom - px(OVERLAP)), corner);
                path.line_to(point(outer, bottom));
                path.line_to(point(inner, bottom));
                path.close();
                match path.build() {
                    Ok(path) => window.paint_path(path, fill),
                    Err(error) => tracing::error!(%error, "the shape of a toast was not drawn"),
                }
            }
        },
    )
    .absolute()
    .inset_0()
}

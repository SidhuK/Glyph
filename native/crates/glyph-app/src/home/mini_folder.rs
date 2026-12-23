use gpui::{Canvas, Hsla, PathBuilder, Styled as _, canvas, point, px};

const WIDTH: f32 = 13.;
const HEIGHT: f32 = 10.;
const START: (f32, f32) = (0., 4.);
const CURVES: [[(f32, f32); 3]; 10] = [
    [(0., 2.4), (0.6, 1.8), (2., 1.8)],
    [(2., 1.8), (4.2, 1.8), (4.2, 1.8)],
    [(5.8, 1.8), (5.7, 0.), (7.6, 0.)],
    [(7.6, 0.), (11., 0.), (11., 0.)],
    [(12.4, 0.), (13., 0.6), (13., 2.)],
    [(13., 2.), (13., 8.), (13., 8.)],
    [(13., 9.4), (12.4, 10.), (11., 10.)],
    [(11., 10.), (2., 10.), (2., 10.)],
    [(0.6, 10.), (0., 9.4), (0., 8.)],
    [(0., 8.), (0., 4.), (0., 4.)],
];

pub(super) fn mini_folder(color: Hsla) -> Canvas<()> {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let at = |(x, y): (f32, f32)| bounds.origin + point(px(x), px(y));
            let mut path = PathBuilder::fill();
            path.move_to(at(START));
            for [first, second, end] in CURVES {
                path.cubic_bezier_to(at(end), at(first), at(second));
            }
            path.close();
            match path.build() {
                Ok(path) => window.paint_path(path, color),
                Err(error) => tracing::warn!(%error, "a small folder could not be drawn"),
            }
        },
    )
    .flex_none()
    .w(px(WIDTH))
    .h(px(HEIGHT))
}

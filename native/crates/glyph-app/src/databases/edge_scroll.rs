use gpui::{Bounds, Pixels, Point, point, px};

const EDGE: f32 = 48.;
const FASTEST: f32 = 14.;

fn step(position: Pixels, start: Pixels, end: Pixels) -> Pixels {
    let into = |distance: Pixels| (1. - (distance / px(EDGE)).max(0.)).max(0.);
    px(FASTEST) * (into(position - start) - into(end - position))
}

pub fn edge_step(position: Point<Pixels>, bounds: Bounds<Pixels>) -> Point<Pixels> {
    if !bounds.contains(&position) {
        return Point::default();
    }
    point(
        step(position.x, bounds.left(), bounds.right()),
        step(position.y, bounds.top(), bounds.bottom()),
    )
}

pub fn scrolled_by(
    offset: Point<Pixels>,
    step: Point<Pixels>,
    max: Point<Pixels>,
) -> Point<Pixels> {
    point(
        (offset.x + step.x).clamp(-max.x, px(0.)),
        (offset.y + step.y).clamp(-max.y, px(0.)),
    )
}

#[cfg(test)]
mod tests {
    use gpui::size;

    use super::*;

    #[test]
    fn a_drag_scrolls_only_near_an_edge() {
        let bounds = Bounds::new(point(px(100.), px(0.)), size(px(400.), px(300.)));
        assert_eq!(
            edge_step(point(px(300.), px(150.)), bounds),
            Point::default()
        );
        let near = edge_step(point(px(499.), px(150.)), bounds);
        assert!(near.x < px(-13.) && near.y == px(0.));
        assert!(edge_step(point(px(300.), px(4.)), bounds).y > px(12.));
        assert_eq!(edge_step(point(px(20.), px(4.)), bounds), Point::default());
        let max = point(px(50.), px(0.));
        assert_eq!(
            scrolled_by(point(px(-45.), px(0.)), near, max),
            point(px(-50.), px(0.))
        );
    }
}

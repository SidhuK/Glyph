use gpui::{Pixels, Point};

pub(super) const GUTTER: f32 = 34.;
pub(super) const MONTHS: f32 = 17.;
pub(super) const DAYS: usize = 7;

const LEAST_PITCH: f32 = 4.;
const GAP: f32 = 3.;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Sizes {
    pub left: f32,
    pub pitch: f32,
    pub cell: f32,
}

fn gap(pitch: f32) -> f32 {
    match pitch {
        pitch if pitch > 12. => GAP,
        pitch if pitch > 5. => 2.,
        _ => 1.,
    }
}

impl Sizes {
    pub fn fit(body: f32, weeks: usize) -> Self {
        let width = (body - GUTTER).max(0.);
        let count = weeks.max(1) as f32;
        let pitch = (width / count).floor().max(LEAST_PITCH);
        Self {
            left: (width + GUTTER - count * pitch + GAP).max(GUTTER),
            pitch,
            cell: pitch - gap(pitch),
        }
    }

    pub fn radius(self) -> f32 {
        (self.cell * 0.27).clamp(1.5, 4.)
    }

    pub fn body_height(self, unfold: f32) -> f32 {
        MONTHS + self.pitch * (DAYS - 1) as f32 * unfold + self.cell
    }

    pub fn cell_at(self, point: Point<Pixels>) -> Option<(usize, usize)> {
        let half_gap = (self.pitch - self.cell) / 2.;
        let along = |at: Pixels| (f32::from(at) + half_gap) / self.pitch;
        let (column, row) = (along(point.x), along(point.y));
        (column >= 0. && row >= 0. && row < DAYS as f32).then_some((column as usize, row as usize))
    }
}

#[cfg(test)]
mod tests {
    use gpui::{point, px};

    use super::*;

    #[test]
    fn the_year_ends_at_the_right_edge() {
        let sizes = Sizes::fit(1000., 53);
        assert_eq!((sizes.pitch, sizes.cell), (18., 15.));
        assert_eq!(sizes.left + 53. * sizes.pitch - GAP, 1000.);
        let narrow = Sizes::fit(150., 53);
        assert_eq!((narrow.pitch, narrow.left), (LEAST_PITCH, GUTTER));
    }

    #[test]
    fn a_point_belongs_to_the_nearest_cell() {
        let sizes = Sizes::fit(1000., 53);
        let at = |x: f32, y: f32| sizes.cell_at(point(px(x), px(y)));
        assert_eq!(at(0., 0.), Some((0, 0)));
        assert_eq!(at(17., 35.), Some((1, 2)));
        assert_eq!(at(5., 127.), None);
        assert_eq!(at(-3., 0.), None);
    }
}

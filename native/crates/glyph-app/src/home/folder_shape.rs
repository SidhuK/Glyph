use std::fmt::Write as _;

use glyph_core::home::{FOLDER_HEIGHT, FOLDER_PEEK, FOLDER_WIDTH};

const PERSPECTIVE: f32 = 420.;
const TILT_DEGREES: f32 = -20.;

const START: (f32, f32) = (0., 31.);
const CURVES: [[(f32, f32); 3]; 9] = [
    [(0., 20.), (4., 16.), (14., 16.)],
    [(14., 16.), (40., 16.), (40., 16.)],
    [(51., 16.), (55., 13.), (61., 7.5)],
    [(66., 2.6), (70., 0.), (79., 0.)],
    [(79., 0.), (104., 0.), (104., 0.)],
    [(114., 0.), (118., 4.), (118., 14.)],
    [(118., 14.), (118., 73.), (118., 73.)],
    [(118., 83.), (114., 87.), (104., 87.)],
    [(104., 87.), (14., 87.), (14., 87.)],
];
const LAST_CURVE: [(f32, f32); 3] = [(4., 87.), (0., 83.), (0., 73.)];

#[derive(Clone, Copy)]
pub(super) struct Tilt(f32);

impl Tilt {
    pub fn of(lift: f32) -> Self {
        Self((TILT_DEGREES * lift).to_radians())
    }

    fn scale_at(self, y: f32) -> f32 {
        let above = FOLDER_HEIGHT - y;
        PERSPECTIVE / (PERSPECTIVE + above * self.0.sin())
    }

    pub fn place(self, (x, y): (f32, f32)) -> (f32, f32) {
        let scale = self.scale_at(y);
        let middle = (
            FOLDER_WIDTH / 2.,
            (FOLDER_PEEK + FOLDER_HEIGHT) / 2. - FOLDER_PEEK,
        );
        let turned = FOLDER_HEIGHT - (FOLDER_HEIGHT - y) * self.0.cos();
        (
            middle.0 + (x - middle.0) * scale,
            middle.1 + (turned - middle.1) * scale,
        )
    }

    pub fn size_at(self, y: f32) -> (f32, f32) {
        let scale = self.scale_at(y);
        (scale, scale * self.0.cos())
    }
}

pub(super) fn folder_path(tilt: Tilt) -> String {
    let mut path = String::new();
    let mut add = |command: &str, points: &[(f32, f32)]| {
        path.push_str(command);
        for point in points {
            let (x, y) = tilt.place(*point);
            if let Err(error) = write!(path, "{x:.2},{y:.2} ") {
                tracing::error!(%error, "a folder outline could not be written");
            }
        }
    };
    add("M", &[START]);
    for curve in CURVES.iter().chain([&LAST_CURVE]) {
        add("C", curve);
    }
    path.push('Z');
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lifted_front_leans_towards_the_reader() {
        let rest = Tilt::of(0.);
        assert_eq!(rest.place((118., 14.)), (118., 14.));
        let lifted = Tilt::of(1.);
        let (right, top) = lifted.place((118., 0.));
        assert!(right > 122. && top > 3. && top < 5.);
        assert_eq!(lifted.place((118., 87.)), (118., 87.));
    }
}

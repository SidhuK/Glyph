use std::f32::consts::PI;

use super::{
    RADIUS,
    sphere::{Camera, Dot, around, dot_scale},
};

const GHOSTS: usize = 8;
const LANES: usize = 10;
const LANE_DOTS: usize = 20;
const TILT: f32 = 0.55;

fn ghost(index: usize) -> [f32; 3] {
    let turn = index as f32 * PI * (3. - 5_f32.sqrt());
    let height = 1. - 2. * (index as f32 + 0.5) / GHOSTS as f32;
    let width = (1. - height * height).sqrt();
    [width * turn.cos(), height, width * turn.sin()]
}

pub fn dots(time: f32) -> Vec<Dot> {
    let radius = RADIUS * 0.78;
    let camera = Camera::new(0., 0.3, 1.);
    let scale = dot_scale();
    let near = |z: f32| (z / radius + 1.) / 2.;
    let mut dots: Vec<Dot> = (0..GHOSTS)
        .map(|index| {
            let [x, y, z] = camera.see(ghost(index).map(|part| part * radius));
            Dot {
                x,
                y,
                z,
                radius: 0.8 * scale,
                white: 0.78,
                alpha: 0.1 + 0.22 * near(z),
            }
        })
        .collect();
    let (tilt_sin, tilt_cos) = TILT.sin_cos();
    let middle = (LANES - 1) as f32 / 2.;
    for lane in 0..LANES {
        let from_middle = lane as f32 - middle;
        let edge = from_middle.abs() / middle;
        dots.extend((0..LANE_DOTS).map(|step| {
            let angle = around(step, LANE_DOTS);
            let wave = 0.16 * (angle * 3. - time * 1.7 + lane as f32 * 0.22).sin()
                + 0.07 * (angle * 5. + time * 1.1).sin();
            let lift = from_middle * 0.075 + wave;
            let place = [
                angle.cos(),
                tilt_cos * angle.sin() - tilt_sin * lift,
                tilt_sin * angle.sin() + tilt_cos * lift,
            ];
            let length = place.iter().map(|part| part * part).sum::<f32>().sqrt();
            let [x, y, z] = camera.see(place.map(|part| part / length * radius));
            Dot {
                x,
                y,
                z,
                radius: (1.18 + 1.824 * near(z)) * (1. - 0.25 * edge) * scale,
                white: 0.52 - 0.44 * near(z) + 0.18 * edge,
                alpha: 0.4 + 0.6 * near(z),
            }
        }));
    }
    dots
}

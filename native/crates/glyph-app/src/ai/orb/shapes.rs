use std::f32::consts::{FRAC_PI_2, TAU};

use super::{ORB_SIZE, RADIUS, sphere::Dot};

const DOTS: usize = 18;
const SAMPLES: usize = 160;
const REST: f32 = 1.4;
const CHANGE: f32 = 0.9;
const SPREAD: f32 = 1.45;
const DOT: f32 = 0.021 * 1.011 * 1.35 * SPREAD;

type Point = [f32; 2];

const TRIANGLE: &[Point] = &[[0., -0.26], [0.24, 0.16], [-0.24, 0.16]];
const SQUARE: &[Point] = &[
    [0., -0.2],
    [0.2, -0.2],
    [0.2, 0.2],
    [-0.2, 0.2],
    [-0.2, -0.2],
];

fn mixed(from: Point, to: Point, part: f32) -> Point {
    std::array::from_fn(|axis| from[axis] + (to[axis] - from[axis]) * part)
}

fn along(corners: &[Point], part: f32) -> Point {
    let sides = corners.iter().zip(corners.iter().cycle().skip(1));
    let lengths: Vec<f32> = sides
        .clone()
        .map(|(from, to)| (to[0] - from[0]).hypot(to[1] - from[1]))
        .collect();
    let mut left = part * lengths.iter().sum::<f32>();
    let last = corners.len() - 1;
    for (index, ((from, to), length)) in sides.zip(&lengths).enumerate() {
        if left <= *length || index == last {
            return mixed(*from, *to, (left / length).min(1.));
        }
        left -= length;
    }
    corners[0]
}

fn outline(shape: usize, part: f32) -> Point {
    match shape % 3 {
        0 => {
            let (sin, cos) = (part * TAU - FRAC_PI_2).sin_cos();
            [cos * 0.24, sin * 0.24]
        }
        1 => along(TRIANGLE, part),
        _ => along(SQUARE, part),
    }
}

pub fn dots(time: f32) -> Vec<Dot> {
    let turn = REST + CHANGE;
    let shape = (time / turn) as usize;
    let within = time % turn;
    let part = ((within - REST) / CHANGE).max(0.);
    let change = part * part * (3. - 2. * part);
    let samples: Vec<Point> = (0..SAMPLES)
        .map(|sample| {
            let at = sample as f32 / SAMPLES as f32;
            mixed(outline(shape, at), outline(shape + 1, at), change).map(|side| side * SPREAD)
        })
        .collect();
    let breath = 1. + 0.02 * (within * 3.1).sin();
    (0..DOTS)
        .map(|dot| {
            let [x, y] = along(&samples, dot as f32 / DOTS as f32);
            Dot {
                x: RADIUS + x * breath * ORB_SIZE,
                y: RADIUS + y * breath * ORB_SIZE,
                z: 0.,
                radius: (DOT * ORB_SIZE).max(0.35),
                white: 0.1,
                alpha: 1.,
            }
        })
        .collect()
}

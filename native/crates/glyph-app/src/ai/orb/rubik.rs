use std::f32::consts::{FRAC_PI_2, PI};

use super::{
    RADIUS,
    sphere::{Camera, Dot, Place, around, dot_scale, noise},
};

const RINGS: usize = 4;
const RING_DOTS: f32 = 12.;
const MOVES: usize = 14;
const MOVE_SECONDS: f32 = 0.42;
const REST_SECONDS: f32 = 1.2;

struct Move {
    axis: usize,
    low: f32,
    angle: f32,
}

struct Progress {
    amounts: [f32; MOVES],
    active: Option<usize>,
}

fn moves() -> [Move; MOVES] {
    std::array::from_fn(|index| {
        let seed = index as f32;
        let layer = (noise(seed, 5.9) * 4.).floor().min(3.);
        let is_forward = noise(seed, 7.7) < 0.5;
        Move {
            axis: ((noise(seed, 2.3) * 3.) as usize).min(2),
            low: -1. + 0.5 * layer,
            angle: if is_forward { FRAC_PI_2 } else { -FRAC_PI_2 },
        }
    })
}

fn progress(time: f32) -> Progress {
    let turning = 2. * MOVES as f32 * MOVE_SECONDS;
    let now = time % (turning + REST_SECONDS);
    let mut amounts = [0.; MOVES];
    if now >= turning {
        return Progress {
            amounts,
            active: None,
        };
    }
    let step = (now / MOVE_SECONDS) as usize;
    let part = (now - step as f32 * MOVE_SECONDS) / MOVE_SECONDS;
    let eased = 1. - (1. - (part / 0.7).min(1.)).powi(3);
    let (active, amount) = if step < MOVES {
        (step, eased)
    } else {
        (2 * MOVES - 1 - step, 1. - eased)
    };
    amounts[..active].fill(1.);
    amounts[active] = amount;
    Progress {
        amounts,
        active: Some(active),
    }
}

fn turned(mut place: Place, moves: &[Move; MOVES], progress: &Progress) -> (Place, bool) {
    let mut is_active = false;
    for (index, (turn, amount)) in moves.iter().zip(progress.amounts).enumerate() {
        let layer = turn.low..turn.low + 0.5;
        if amount <= 0. || !layer.contains(&place[turn.axis]) {
            continue;
        }
        is_active |= progress.active == Some(index);
        let (sin, cos) = (turn.angle * amount).sin_cos();
        let [x, y, z] = place;
        place = match turn.axis {
            0 => [x, y * cos - z * sin, y * sin + z * cos],
            1 => [x * cos + z * sin, y, z * cos - x * sin],
            _ => [x * cos - y * sin, x * sin + y * cos, z],
        };
    }
    (place, is_active)
}

pub fn dots(time: f32) -> Vec<Dot> {
    let camera = Camera::new(time * 0.55, 0.35 + 0.1 * (time * 0.9).sin(), RADIUS * 0.82);
    let (moves, progress, scale) = (moves(), progress(time), dot_scale());
    let mut dots = Vec::new();
    for ring in 0..=RINGS {
        let latitude = -FRAC_PI_2 + ring as f32 / RINGS as f32 * PI;
        let (height, width) = latitude.sin_cos();
        let count = ((width.abs() * RING_DOTS).round() as usize).max(1);
        dots.extend((0..count).map(|step| {
            let (sin, cos) = around(step, count).sin_cos();
            let place = [width * cos, height, width * sin];
            let (place, is_active) = turned(place, &moves, &progress);
            let [x, y, z] = camera.see(place);
            let near = (z + 1.) / 2.;
            let (grown, darker) = if is_active { (0.57, 0.14) } else { (0., 0.) };
            Dot {
                x,
                y,
                z,
                radius: (1.14 + 3.23 * near + grown) * scale,
                white: 0.62 - 0.54 * near - darker,
                alpha: 1.,
            }
        }));
    }
    dots
}

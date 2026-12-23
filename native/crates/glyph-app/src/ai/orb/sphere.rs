use std::f32::consts::TAU;

use super::{ORB_SIZE, RADIUS};

pub type Place = [f32; 3];

#[derive(Clone, Copy, Debug)]
pub struct Dot {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub radius: f32,
    pub white: f32,
    pub alpha: f32,
}

pub struct Camera {
    turn: (f32, f32),
    tilt: (f32, f32),
    scale: f32,
}

impl Camera {
    pub fn new(turn: f32, tilt: f32, scale: f32) -> Self {
        Self {
            turn: turn.sin_cos(),
            tilt: tilt.sin_cos(),
            scale,
        }
    }

    pub fn see(&self, [x, y, z]: Place) -> Place {
        let ((turn_sin, turn_cos), (tilt_sin, tilt_cos)) = (self.turn, self.tilt);
        let across = x * turn_cos + z * turn_sin;
        let deep = z * turn_cos - x * turn_sin;
        let up = y * tilt_cos - deep * tilt_sin;
        let depth = y * tilt_sin + deep * tilt_cos;
        [
            RADIUS + across * self.scale,
            RADIUS - up * self.scale,
            depth,
        ]
    }
}

pub fn dot_scale() -> f32 {
    (ORB_SIZE / 300.).powf(0.6)
}

pub fn noise(seed: f32, salt: f32) -> f32 {
    let value = (f64::from(seed) * 12.9898 + f64::from(salt) * 78.233).sin() * 43758.5453;
    (value - value.floor()) as f32
}

pub fn around(step: usize, steps: usize) -> f32 {
    step as f32 / steps as f32 * TAU
}

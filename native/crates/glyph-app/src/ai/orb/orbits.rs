use super::{
    RADIUS,
    sphere::{Camera, Dot, Place, around, dot_scale, noise},
};

const ORBITS: usize = 3;
const TRAIL: usize = 10;
const PARTICLES: usize = 3;

struct Orbit {
    first: Place,
    second: Place,
    radius: f32,
}

impl Orbit {
    fn new(index: usize) -> Self {
        let seed = index as f32;
        let turn = noise(seed, 1.7) * std::f32::consts::TAU;
        let tilt = (2. * noise(seed, 5.2) - 1.).acos();
        let axis = [tilt.sin() * turn.cos(), tilt.cos(), tilt.sin() * turn.sin()];
        let length = axis[0].hypot(axis[1]).max(1e-6);
        let first = [-axis[1] / length, axis[0] / length, 0.];
        let second = [
            -axis[2] * first[1],
            axis[2] * first[0],
            axis[0] * first[1] - axis[1] * first[0],
        ];
        Self {
            first,
            second,
            radius: RADIUS * 0.82 * (0.45 + 0.52 * noise(seed, 1.7)),
        }
    }

    fn at(&self, angle: f32) -> Place {
        let (sin, cos) = angle.sin_cos();
        std::array::from_fn(|axis| (self.first[axis] * cos + self.second[axis] * sin) * self.radius)
    }
}

pub fn dots(time: f32) -> Vec<Dot> {
    let camera = Camera::new(time * 0.12, 0.3, 1.);
    let scale = dot_scale();
    let mut dots = Vec::with_capacity(ORBITS * (TRAIL + PARTICLES));
    for index in 0..ORBITS {
        let orbit = Orbit::new(index);
        let pace = noise(index as f32, 8.9);
        let direction = if pace > 0.5 { 1. } else { -1. };
        let speed = (0.25 + 0.55 * pace) * direction;
        let start = noise(index as f32, 5.2) * 6.;
        let near = |z: f32| (z / orbit.radius + 1.) / 2.;
        dots.extend((0..TRAIL).map(|step| {
            let [x, y, z] = camera.see(orbit.at(around(step, TRAIL)));
            Dot {
                x,
                y,
                z,
                radius: 2.16 * scale,
                white: 0.72,
                alpha: 0.5 * (0.4 + 0.6 * near(z)),
            }
        }));
        dots.extend((0..PARTICLES).map(|step| {
            let angle = time * speed + around(step, PARTICLES) + start;
            let [x, y, z] = camera.see(orbit.at(angle));
            Dot {
                x,
                y,
                z,
                radius: (2.88 + 3.84 * near(z)) * scale,
                white: 0.3 - 0.22 * near(z),
                alpha: 1.,
            }
        }));
    }
    dots
}

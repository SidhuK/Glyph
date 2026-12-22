use super::force_tree::{ForceTree, Mass};
use super::weighted_graph::{Body, Point, WeightedEdge};

const SCALING: f64 = 10.0;
const GRAVITY: f64 = 0.05;
const MAX_FORCE: f64 = 10.0;
const OVERLAP_FORCE: f64 = 100.0;

#[derive(Clone, Copy, Debug)]
pub(super) struct ForceAtlas {
    pub iterations: usize,
    pub keeps_bodies_apart: bool,
    pub uses_tree: bool,
}

struct Motion {
    force: Vec<Point>,
    previous: Vec<Point>,
    convergence: Vec<f64>,
}

fn add(force: &mut Point, x: f64, y: f64) {
    force.x += x;
    force.y += y;
}

impl ForceAtlas {
    pub fn run(&self, bodies: &mut [Body], edges: &[WeightedEdge]) {
        let mut masses = vec![1.0; bodies.len()];
        for edge in edges {
            masses[edge.left] += edge.weight;
            masses[edge.right] += edge.weight;
        }
        let mut motion = Motion {
            force: vec![Point::default(); bodies.len()],
            previous: vec![Point::default(); bodies.len()],
            convergence: vec![1.0; bodies.len()],
        };
        let slow_down = 1.0 + (bodies.len() as f64).ln();
        for _ in 0..self.iterations {
            std::mem::swap(&mut motion.force, &mut motion.previous);
            motion.force.fill(Point::default());
            self.repel(bodies, &masses, &mut motion.force);
            for ((force, body), mass) in motion.force.iter_mut().zip(bodies.iter()).zip(&masses) {
                let pull = GRAVITY * mass;
                add(force, -body.center.x * pull, -body.center.y * pull);
            }
            self.attract(bodies, edges, &mut motion.force);
            self.apply(bodies, &masses, &mut motion, slow_down);
        }
    }

    fn repel(&self, bodies: &[Body], masses: &[f64], force: &mut [Point]) {
        if self.uses_tree {
            let masses: Vec<Mass> = bodies
                .iter()
                .zip(masses)
                .map(|(body, mass)| Mass {
                    at: body.center,
                    mass: *mass,
                })
                .collect();
            let tree = ForceTree::new(&masses);
            for (node, force) in force.iter_mut().enumerate() {
                *force = tree.push(node, &masses, SCALING);
            }
            return;
        }
        for left in 0..bodies.len() {
            for right in 0..left {
                let (x, y, distance) = self.gap(bodies, left, right);
                let strength = SCALING * masses[left] * masses[right];
                let factor = if distance > 0.0 {
                    strength / (distance * distance)
                } else if distance < 0.0 {
                    strength * OVERLAP_FORCE
                } else {
                    continue;
                };
                add(&mut force[left], x * factor, y * factor);
                add(&mut force[right], -x * factor, -y * factor);
            }
        }
    }

    fn gap(&self, bodies: &[Body], left: usize, right: usize) -> (f64, f64, f64) {
        let (left, right) = (bodies[left], bodies[right]);
        let x = left.center.x - right.center.x;
        let y = left.center.y - right.center.y;
        let distance = (x * x + y * y).sqrt();
        if self.keeps_bodies_apart {
            (x, y, distance - left.radius - right.radius)
        } else {
            (x, y, distance)
        }
    }

    fn attract(&self, bodies: &[Body], edges: &[WeightedEdge], force: &mut [Point]) {
        for edge in edges {
            let (x, y, distance) = self.gap(bodies, edge.left, edge.right);
            if self.keeps_bodies_apart && distance <= 0.0 {
                continue;
            }
            add(&mut force[edge.left], -x * edge.weight, -y * edge.weight);
            add(&mut force[edge.right], x * edge.weight, y * edge.weight);
        }
    }

    fn apply(&self, bodies: &mut [Body], masses: &[f64], motion: &mut Motion, slow_down: f64) {
        for (node, body) in bodies.iter_mut().enumerate() {
            let previous = motion.previous[node];
            let force = &mut motion.force[node];
            let strength = force.x.hypot(force.y);
            if self.keeps_bodies_apart && strength > MAX_FORCE {
                force.x *= MAX_FORCE / strength;
                force.y *= MAX_FORCE / strength;
            }
            let swinging = masses[node] * (previous.x - force.x).hypot(previous.y - force.y);
            let traction = (previous.x + force.x).hypot(previous.y + force.y) / 2.0;
            let calm = 1.0 + swinging.sqrt();
            let speed = if self.keeps_bodies_apart {
                0.1 * traction.ln_1p() / calm
            } else {
                let speed = motion.convergence[node] * traction.ln_1p() / calm;
                motion.convergence[node] = (speed * strength * strength / calm).sqrt().min(1.0);
                speed
            };
            body.center.x += force.x * speed / slow_down;
            body.center.y += force.y * speed / slow_down;
        }
    }
}

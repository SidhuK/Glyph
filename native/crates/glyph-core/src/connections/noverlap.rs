use std::collections::HashSet;

use super::random::random_unit;
use super::weighted_graph::Body;

const GRID_SIZE: usize = 20;
const EXPANSION: f64 = 1.1;
const STEP: f64 = 0.3;
const SAME_SPOT_JITTER: f64 = 0.01;

struct Axis {
    start: f64,
    length: f64,
}

impl Axis {
    fn of(bodies: &[Body], margin: f64, position: impl Fn(&Body) -> f64) -> Self {
        let (low, high) =
            bodies
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), body| {
                    let reach = body.radius + margin;
                    (
                        low.min(position(body) - reach),
                        high.max(position(body) + reach),
                    )
                });
        let length = (high - low) * EXPANSION;
        Self {
            start: (low + high - length) / 2.0,
            length,
        }
    }

    fn cells(&self, position: f64, reach: f64) -> std::ops::RangeInclusive<usize> {
        let cell = |at: f64| {
            let share = (at - self.start) / self.length;
            ((share * GRID_SIZE as f64) as usize).min(GRID_SIZE - 1)
        };
        cell(position - reach)..=cell(position + reach)
    }
}

fn spread_once(bodies: &mut [Body], margin: f64) -> bool {
    let columns = Axis::of(bodies, margin, |body| body.center.x);
    let rows = Axis::of(bodies, margin, |body| body.center.y);
    let mut grid: Vec<Vec<usize>> = vec![Vec::new(); GRID_SIZE * GRID_SIZE];
    for (index, body) in bodies.iter().enumerate() {
        let reach = body.radius + margin;
        for column in columns.cells(body.center.x, reach) {
            for row in rows.cells(body.center.y, reach) {
                grid[column * GRID_SIZE + row].push(index);
            }
        }
    }
    let mut pushes = vec![(0.0, 0.0); bodies.len()];
    let mut seen = HashSet::new();
    let mut has_overlap = false;
    for cell in &grid {
        for (position, left) in cell.iter().enumerate() {
            for right in &cell[position + 1..] {
                let (fixed, pushed) = (bodies[*left], bodies[*right]);
                let x = pushed.center.x - fixed.center.x;
                let y = pushed.center.y - fixed.center.y;
                let distance = x.hypot(y);
                if distance >= fixed.radius + pushed.radius + 2.0 * margin
                    || !seen.insert((*left, *right))
                {
                    continue;
                }
                has_overlap = true;
                let push = &mut pushes[*right];
                if distance > 0.0 {
                    push.0 += x / distance * (1.0 + fixed.radius);
                    push.1 += y / distance * (1.0 + fixed.radius);
                } else {
                    let pair = format!("{left}:{right}");
                    push.0 += columns.length * SAME_SPOT_JITTER * (0.5 - random_unit(&pair, 5));
                    push.1 += rows.length * SAME_SPOT_JITTER * (0.5 - random_unit(&pair, 6));
                }
            }
        }
    }
    for (body, (x, y)) in bodies.iter_mut().zip(pushes) {
        body.center.x += x * STEP;
        body.center.y += y * STEP;
    }
    has_overlap
}

pub(super) fn remove_overlaps(bodies: &mut [Body], margin: f64, iterations: usize) {
    for _ in 0..iterations {
        if !spread_once(bodies, margin) {
            return;
        }
    }
}

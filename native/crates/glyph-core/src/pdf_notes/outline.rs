use super::Quad;

const DIGITS: f32 = 10_000.;
const EDGE: f32 = 0.001;

type Point = [f32; 2];

struct Side {
    x: f32,
    top: f32,
    bottom: f32,
    is_start: bool,
}

pub struct Outline {
    pub rect: [f32; 4],
    pub paths: Vec<Vec<Point>>,
}

fn sides(quads: &[Quad], [width, height]: Point) -> Vec<Side> {
    let snap = |value: f32, page: f32, up: bool| {
        let share = value / page * DIGITS;
        (if up { share.ceil() } else { share.floor() }) / DIGITS * page
    };
    let mut sides: Vec<Side> = quads
        .iter()
        .flat_map(|quad| {
            let [left, right] = [quad[0].min(quad[2]), quad[0].max(quad[2])];
            let [top, bottom] = [quad[1].min(quad[5]), quad[1].max(quad[5])];
            let left = snap(left - EDGE * width, width, false);
            let right = snap(right + EDGE * width, width, true);
            let top = snap(top - EDGE * height, height, false);
            let bottom = snap(bottom + EDGE * height, height, true);
            [(left, true), (right, false)].map(|(x, is_start)| Side {
                x,
                top,
                bottom,
                is_start,
            })
        })
        .collect();
    sides.sort_by(|a, b| {
        a.x.total_cmp(&b.x)
            .then(b.is_start.cmp(&a.is_start))
            .then(a.top.total_cmp(&b.top))
            .then(a.bottom.total_cmp(&b.bottom))
    });
    sides
}

fn uncovered(side: &Side, open: &[(f32, f32)]) -> Vec<(f32, f32)> {
    open.iter()
        .fold(vec![(side.top, side.bottom)], |parts, &(from, to)| {
            parts
                .into_iter()
                .flat_map(|(top, bottom)| [(top, bottom.min(from)), (top.max(to), bottom)])
                .filter(|(top, bottom)| top < bottom)
                .collect()
        })
}

fn edges(sides: &[Side]) -> Vec<[Point; 2]> {
    let mut open: Vec<(f32, f32)> = Vec::new();
    let mut edges = Vec::new();
    for side in sides {
        let span = (side.top, side.bottom);
        if !side.is_start {
            if let Some(at) = open.iter().position(|known| *known == span) {
                open.swap_remove(at);
            }
        }
        let parts = uncovered(side, &open).into_iter();
        edges.extend(parts.map(|(top, bottom)| [[side.x, top], [side.x, bottom]]));
        if side.is_start {
            open.push(span);
        }
    }
    edges
}

fn joined(edges: &[[Point; 2]]) -> Vec<Vec<Point>> {
    let mut ends: Vec<(usize, usize)> =
        (0..edges.len()).flat_map(|at| [(at, 0), (at, 1)]).collect();
    ends.sort_by(|a, b| {
        let (a, b) = (edges[a.0][a.1], edges[b.0][b.1]);
        a[1].total_cmp(&b[1]).then(a[0].total_cmp(&b[0]))
    });
    let mut across = vec![[(0, 0); 2]; edges.len()];
    for pair in ends.chunks_exact(2) {
        across[pair[0].0][pair[0].1] = pair[1];
        across[pair[1].0][pair[1].1] = pair[0];
    }
    let mut seen = vec![false; edges.len()];
    let mut paths = Vec::new();
    for first in 0..edges.len() {
        let mut path = Vec::new();
        let mut at = (first, 1);
        while !seen[at.0] {
            seen[at.0] = true;
            let far = 1 - at.1;
            path.extend([edges[at.0][at.1], edges[at.0][far]]);
            at = across[at.0][far];
        }
        if !path.is_empty() {
            paths.push(path);
        }
    }
    paths
}

pub fn outline(quads: &[Quad], page: Point) -> Outline {
    let sides = sides(quads, page);
    let rect = sides.iter().fold(
        [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
        |[left, top, right, bottom], side| {
            [
                left.min(side.x),
                top.min(side.top),
                right.max(side.x),
                bottom.max(side.bottom),
            ]
        },
    );
    Outline {
        rect,
        paths: joined(&edges(&sides)),
    }
}

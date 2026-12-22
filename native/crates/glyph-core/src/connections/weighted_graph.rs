use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Body {
    pub center: Point,
    pub radius: f64,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct WeightedEdge {
    pub left: usize,
    pub right: usize,
    pub weight: f64,
}

#[derive(Debug, Default)]
pub(super) struct WeightedGraph {
    pub edges: Vec<WeightedEdge>,
    neighbors: Vec<Vec<usize>>,
    edge_between: HashMap<(usize, usize), usize>,
}

impl WeightedGraph {
    pub fn with_order(order: usize) -> Self {
        Self {
            neighbors: vec![Vec::new(); order],
            ..Self::default()
        }
    }

    pub fn order(&self) -> usize {
        self.neighbors.len()
    }

    pub fn degree(&self, node: usize) -> usize {
        self.neighbors[node].len()
    }

    pub fn add_weight(&mut self, left: usize, right: usize, weight: f64) {
        if left == right {
            return;
        }
        let pair = (left.min(right), left.max(right));
        if let Some(edge) = self.edge_between.get(&pair) {
            self.edges[*edge].weight += weight;
            return;
        }
        let edge = self.edges.len();
        self.edge_between.insert(pair, edge);
        self.edges.push(WeightedEdge {
            left,
            right,
            weight,
        });
        self.neighbors[left].push(edge);
        self.neighbors[right].push(edge);
    }

    pub fn links(&self, node: usize) -> impl Iterator<Item = (usize, f64)> + '_ {
        self.neighbors[node].iter().map(move |edge| {
            let edge = self.edges[*edge];
            let other = if edge.left == node {
                edge.right
            } else {
                edge.left
            };
            (other, edge.weight)
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Bounds {
    pub min: Point,
    pub max: Point,
}

impl Bounds {
    pub fn of(points: impl Iterator<Item = Point>) -> Option<Self> {
        points.fold(None, |bounds, point| {
            let Bounds { min, max } = bounds.unwrap_or(Bounds {
                min: point,
                max: point,
            });
            Some(Bounds {
                min: Point {
                    x: min.x.min(point.x),
                    y: min.y.min(point.y),
                },
                max: Point {
                    x: max.x.max(point.x),
                    y: max.y.max(point.y),
                },
            })
        })
    }

    pub fn width(&self) -> f64 {
        self.max.x - self.min.x
    }

    pub fn height(&self) -> f64 {
        self.max.y - self.min.y
    }

    pub fn center(&self) -> Point {
        Point {
            x: (self.min.x + self.max.x) / 2.0,
            y: (self.min.y + self.max.y) / 2.0,
        }
    }
}

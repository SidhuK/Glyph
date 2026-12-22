use std::collections::HashMap;
use std::f64::consts::PI;

use super::communities::Communities;
use super::force_atlas::ForceAtlas;
use super::noverlap::remove_overlaps;
use super::random::random_unit;
use super::weighted_graph::{Body, Bounds, Point, WeightedEdge, WeightedGraph};

pub(super) const NODE_SPACING: f64 = 12.0;
const BASE_NODE_RADIUS: f64 = 1.5;
const DEGREE_RADIUS_SCALE: f64 = 0.9;
const MAX_NODE_RADIUS: f64 = 9.0;
const NODE_MARGIN: f64 = 1.5;
const NODE_OVERLAP_ITERATIONS: usize = 60;
const TREE_MIN_ORDER: usize = 800;
const CLUSTER_GAP: f64 = NODE_SPACING * 2.0;
const CLUSTER_GAP_SHARE: f64 = 0.2;
const CLUSTER_ITERATIONS: usize = 300;
const CLUSTER_OVERLAP_ITERATIONS: usize = 200;

struct Cluster {
    points: Vec<(usize, Point)>,
    radius: f64,
}

pub(super) fn golden_angle_point(index: usize, distance: f64) -> Point {
    let angle = index as f64 * PI * (3.0 - 5f64.sqrt());
    Point {
        x: angle.cos() * distance,
        y: angle.sin() * distance,
    }
}

fn force_iterations(order: usize) -> usize {
    ((6_000.0 / (order as f64).sqrt()).round() as usize).clamp(80, 600)
}

fn settle(bodies: &mut [Body], edges: &[WeightedEdge], iterations: usize, is_apart: bool) {
    ForceAtlas {
        iterations,
        keeps_bodies_apart: is_apart,
        uses_tree: bodies.len() >= TREE_MIN_ORDER,
    }
    .run(bodies, edges);
}

fn center_and_scale(bodies: &mut [Body], extent: Option<f64>) {
    let Some(bounds) = Bounds::of(bodies.iter().map(|body| body.center)) else {
        return;
    };
    let current = bounds.width().max(bounds.height());
    let scale = extent
        .filter(|_| current > 0.0)
        .map_or(1.0, |extent| extent / current);
    let center = bounds.center();
    for body in bodies {
        body.center = Point {
            x: (body.center.x - center.x) * scale,
            y: (body.center.y - center.y) * scale,
        };
    }
}

fn lay_out_community(communities: &Communities, members: &[usize]) -> Cluster {
    let graph = &communities.graph;
    let spread = NODE_SPACING * (members.len() as f64).sqrt();
    let mut bodies: Vec<Body> = members
        .iter()
        .map(|node| {
            let id = communities.ids[*node];
            let angle = random_unit(id, 1) * PI * 2.0;
            let distance = spread * random_unit(id, 2).sqrt();
            let radius =
                BASE_NODE_RADIUS + (graph.degree(*node) as f64).sqrt() * DEGREE_RADIUS_SCALE;
            Body {
                center: Point {
                    x: angle.cos() * distance,
                    y: angle.sin() * distance,
                },
                radius: radius.min(MAX_NODE_RADIUS),
            }
        })
        .collect();
    let positions: HashMap<usize, usize> = members
        .iter()
        .enumerate()
        .map(|(position, node)| (*node, position))
        .collect();
    let mut edges = Vec::new();
    for (left, node) in members.iter().enumerate() {
        for (other, weight) in graph.links(*node).filter(|(other, _)| node < other) {
            if let Some(right) = positions.get(&other).copied() {
                edges.push(WeightedEdge {
                    left,
                    right,
                    weight,
                });
            }
        }
    }
    if bodies.len() > 1 {
        let iterations = force_iterations(bodies.len());
        settle(&mut bodies, &edges, iterations, false);
        center_and_scale(&mut bodies, Some(spread * 2.0));
        remove_overlaps(&mut bodies, NODE_MARGIN, NODE_OVERLAP_ITERATIONS);
    }
    center_and_scale(&mut bodies, None);
    Cluster {
        radius: bodies.iter().fold(0.0, |radius, body| {
            radius.max(body.center.x.hypot(body.center.y) + body.radius)
        }),
        points: members
            .iter()
            .copied()
            .zip(bodies.iter().map(|body| body.center))
            .collect(),
    }
}

fn cluster_links(graph: &WeightedGraph, clusters: &[Cluster]) -> WeightedGraph {
    let mut owners = vec![None; graph.order()];
    for (index, cluster) in clusters.iter().enumerate() {
        for (node, _) in &cluster.points {
            owners[*node] = Some(index);
        }
    }
    let mut links = WeightedGraph::with_order(clusters.len());
    for edge in &graph.edges {
        if let (Some(left), Some(right)) = (owners[edge.left], owners[edge.right]) {
            links.add_weight(left, right, edge.weight);
        }
    }
    links
}

fn clearing_scale(discs: &[Body]) -> f64 {
    let mut scale: f64 = 0.0;
    for (index, left) in discs.iter().enumerate() {
        for right in &discs[index + 1..] {
            let distance = (left.center.x - right.center.x)
                .hypot(left.center.y - right.center.y)
                .max(f64::EPSILON);
            let radii = left.radius + right.radius;
            let gap = radii + CLUSTER_GAP + radii * CLUSTER_GAP_SHARE;
            scale = scale.max(gap / distance);
        }
    }
    if scale > 0.0 {
        scale
    } else {
        1.0
    }
}

fn cluster_centers(graph: &WeightedGraph, clusters: &[Cluster]) -> Vec<Point> {
    let area: f64 = clusters
        .iter()
        .map(|cluster| (cluster.radius + CLUSTER_GAP).powi(2))
        .sum();
    let count = clusters.len() as f64;
    let mut discs: Vec<Body> = clusters
        .iter()
        .enumerate()
        .map(|(index, cluster)| Body {
            center: golden_angle_point(index, (area * (index as f64 + 0.5) / count).sqrt()),
            radius: cluster.radius,
        })
        .collect();
    if discs.len() > 1 {
        let links = cluster_links(graph, clusters);
        settle(&mut discs, &links.edges, CLUSTER_ITERATIONS, true);
        remove_overlaps(&mut discs, CLUSTER_GAP, CLUSTER_OVERLAP_ITERATIONS);
    }
    let scale = clearing_scale(&discs);
    discs
        .iter()
        .map(|disc| Point {
            x: disc.center.x * scale,
            y: disc.center.y * scale,
        })
        .collect()
}

pub(super) fn lay_out_clusters(communities: &Communities) -> Vec<(usize, Point)> {
    let clusters: Vec<Cluster> = communities
        .groups
        .iter()
        .map(|members| lay_out_community(communities, members))
        .collect();
    let centers = cluster_centers(&communities.graph, &clusters);
    let mut rows: Vec<(usize, Point)> = clusters
        .iter()
        .zip(centers)
        .flat_map(|(cluster, center)| {
            cluster.points.iter().map(move |(node, point)| {
                (
                    *node,
                    Point {
                        x: center.x + point.x,
                        y: center.y + point.y,
                    },
                )
            })
        })
        .collect();
    let is_portrait = Bounds::of(rows.iter().map(|(_, point)| *point))
        .is_some_and(|bounds| bounds.height() > bounds.width());
    if is_portrait {
        for (_, point) in &mut rows {
            *point = Point {
                x: point.y,
                y: -point.x,
            };
        }
    }
    rows
}

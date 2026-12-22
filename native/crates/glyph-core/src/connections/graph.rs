use std::cmp::Reverse;
use std::collections::{HashMap, HashSet, VecDeque};

use super::cluster_layout::golden_angle_point;
use super::force_atlas::ForceAtlas;
use super::layout::ConnectionsLayout;
use super::weighted_graph::{Body, Point, WeightedEdge};
use crate::index::types::{LocalNoteConnections, SpaceConnections};

const LABEL_ALL_MAX_NODES: usize = 300;
const LABELLED_HUB_COUNT: usize = 40;
const LOCAL_LAYOUT_ITERATIONS: usize = 120;
const LOCAL_LAYOUT_BUDGET: f64 = 24_000.0;
const LOCAL_TREE_MIN_ORDER: usize = 500;
const LOCAL_SEED_RADIUS: f64 = 100.0;
const NODE_SCALES: [(usize, f32); 4] = [(10_000, 0.6), (5_000, 0.7), (2_000, 0.8), (1_000, 0.9)];
const EDGE_SCALES: [(usize, f32); 5] = [
    (10_000, 0.62),
    (5_000, 0.72),
    (2_000, 0.82),
    (1_000, 0.9),
    (400, 0.96),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    Note,
    Tag,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeRank {
    Hub,
    Title,
    Dot,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConnectionsNode {
    pub id: String,
    pub title: String,
    pub kind: NodeKind,
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub degree: usize,
    pub rank: NodeRank,
    pub is_center: bool,
    pub is_linked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConnectionsEdge {
    pub source: usize,
    pub target: usize,
    pub size: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConnectionsGraph {
    pub nodes: Vec<ConnectionsNode>,
    pub edges: Vec<ConnectionsEdge>,
    neighbors: Vec<Vec<usize>>,
    index: HashMap<String, usize>,
}

#[derive(Clone, Copy)]
struct NodeSizing {
    base: f32,
    step: f32,
    max: f32,
}

const SPACE_SIZING: NodeSizing = NodeSizing {
    base: 3.0,
    step: 2.0,
    max: 11.0,
};
const LOCAL_SIZING: NodeSizing = NodeSizing {
    base: 4.0,
    step: 1.6,
    max: 10.0,
};

fn scale_for(tiers: &[(usize, f32)], count: usize) -> f32 {
    tiers
        .iter()
        .find(|(minimum, _)| count >= *minimum)
        .map_or(1.0, |(_, scale)| *scale)
}

impl ConnectionsNode {
    pub fn label(&self) -> String {
        if self.kind == NodeKind::Tag && !self.title.starts_with('#') {
            format!("#{}", self.title)
        } else {
            self.title.clone()
        }
    }

    fn matches(&self, needle: &str) -> bool {
        self.title.to_lowercase().contains(needle)
            || self.id.replace('\\', "/").to_lowercase().contains(needle)
    }
}

impl ConnectionsGraph {
    fn add_node(&mut self, id: &str, title: &str, kind: NodeKind, is_center: bool) {
        if self.index.contains_key(id) {
            return;
        }
        self.index.insert(id.to_string(), self.nodes.len());
        self.neighbors.push(Vec::new());
        self.nodes.push(ConnectionsNode {
            id: id.to_string(),
            title: if title.is_empty() { id } else { title }.to_string(),
            kind,
            x: 0.0,
            y: 0.0,
            size: 1.0,
            degree: 0,
            rank: NodeRank::Dot,
            is_center,
            is_linked: false,
        });
    }

    fn add_edge(&mut self, source: &str, target: &str, size: f32) {
        let (Some(source), Some(target)) = (self.position(source), self.position(target)) else {
            return;
        };
        if source == target {
            return;
        }
        self.edges.push(ConnectionsEdge {
            source,
            target,
            size,
        });
        self.neighbors[source].push(target);
        self.neighbors[target].push(source);
    }

    fn rank_nodes(&mut self, sizing: NodeSizing, scale: f32, rest: NodeRank, hubs: &[usize]) {
        for node in 0..self.nodes.len() {
            let degree = self.neighbors[node].len();
            let has_note = self.neighbors[node]
                .iter()
                .any(|other| self.nodes[*other].kind == NodeKind::Note);
            let node = &mut self.nodes[node];
            node.degree = degree;
            node.is_linked = node.kind == NodeKind::Tag || has_note;
            node.size =
                (sizing.base + sizing.step * (degree as f32).sqrt()).min(sizing.max) * scale;
            node.rank = rest;
        }
        for hub in hubs {
            self.nodes[*hub].rank = NodeRank::Hub;
        }
    }

    fn dedupe_neighbors(&mut self) {
        for neighbors in &mut self.neighbors {
            neighbors.sort_unstable();
            neighbors.dedup();
        }
    }

    pub fn position(&self, id: &str) -> Option<usize> {
        self.index.get(id).copied()
    }

    pub fn neighbors(&self, node: usize) -> &[usize] {
        &self.neighbors[node]
    }

    pub fn search(&self, query: &str) -> Option<HashSet<usize>> {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() {
            return None;
        }
        let nodes = self.nodes.iter().enumerate();
        Some(
            nodes
                .filter(|(_, node)| node.matches(&needle))
                .map(|(index, _)| index)
                .collect(),
        )
    }

    pub fn shortest_path(&self, from: usize, to: usize) -> Option<Vec<usize>> {
        if from == to || from.max(to) >= self.nodes.len() {
            return None;
        }
        let mut previous: Vec<Option<usize>> = vec![None; self.nodes.len()];
        previous[to] = Some(to);
        let mut queue = VecDeque::from([to]);
        while let Some(node) = queue.pop_front() {
            if node == from {
                let mut path = vec![from];
                let mut current = from;
                while current != to {
                    current = previous[current]?;
                    path.push(current);
                }
                return Some(path);
            }
            for other in &self.neighbors[node] {
                if previous[*other].is_none() {
                    previous[*other] = Some(node);
                    queue.push_back(*other);
                }
            }
        }
        None
    }
}

pub fn space_connections_graph(
    connections: &SpaceConnections,
    layout: &ConnectionsLayout,
) -> ConnectionsGraph {
    let mut graph = ConnectionsGraph::default();
    for node in &connections.nodes {
        graph.add_node(&node.id, &node.title, NodeKind::Note, false);
    }
    for tag in &connections.tags {
        graph.add_node(&tag.id, &tag.title, NodeKind::Tag, false);
    }
    for node in &mut graph.nodes {
        (node.x, node.y) = layout.positions.get(&node.id).copied().unwrap_or_default();
    }
    let edge_count = connections.edges.len() + connections.tag_edges.len();
    let edge_scale = scale_for(&EDGE_SCALES, edge_count);
    for edge in &connections.edges {
        let weight = 1.0 + (edge.weight as f32).ln_1p() * 0.2;
        graph.add_edge(&edge.from_id, &edge.to_id, 0.7 * edge_scale * weight);
    }
    for edge in &connections.tag_edges {
        graph.add_edge(&edge.tag_id, &edge.note_id, 0.55 * edge_scale);
    }
    graph.dedupe_neighbors();
    let mut notes: Vec<usize> = (0..graph.nodes.len())
        .filter(|node| graph.nodes[*node].kind == NodeKind::Note)
        .collect();
    let rest = if notes.len() <= LABEL_ALL_MAX_NODES {
        NodeRank::Title
    } else {
        NodeRank::Dot
    };
    notes.sort_by_key(|node| Reverse(graph.neighbors[*node].len()));
    notes.truncate(LABELLED_HUB_COUNT);
    let scale = scale_for(&NODE_SCALES, graph.nodes.len());
    graph.rank_nodes(SPACE_SIZING, scale, rest, &notes);
    graph
}

fn lay_out_around_center(graph: &mut ConnectionsGraph) {
    let mut ring: Vec<usize> = (0..graph.nodes.len())
        .filter(|node| !graph.nodes[*node].is_center)
        .collect();
    ring.sort_by(|left, right| graph.nodes[*left].id.cmp(&graph.nodes[*right].id));
    let mut bodies = vec![
        Body {
            center: Point::default(),
            radius: 1.0,
        };
        graph.nodes.len()
    ];
    for (index, node) in ring.into_iter().enumerate() {
        let distance = LOCAL_SEED_RADIUS * ((index + 1) as f64).sqrt();
        bodies[node].center = golden_angle_point(index, distance);
    }
    let edges: Vec<WeightedEdge> = graph
        .edges
        .iter()
        .map(|edge| WeightedEdge {
            left: edge.source,
            right: edge.target,
            weight: 1.0,
        })
        .collect();
    if bodies.len() > 1 {
        let affordable = (LOCAL_LAYOUT_BUDGET / bodies.len() as f64).round() as usize;
        ForceAtlas {
            iterations: affordable.clamp(10, LOCAL_LAYOUT_ITERATIONS),
            keeps_bodies_apart: false,
            uses_tree: bodies.len() >= LOCAL_TREE_MIN_ORDER,
        }
        .run(&mut bodies, &edges);
    }
    for (node, body) in graph.nodes.iter_mut().zip(bodies) {
        (node.x, node.y) = (body.center.x as f32, body.center.y as f32);
    }
}

pub fn local_connections_graph(connections: &LocalNoteConnections) -> ConnectionsGraph {
    let mut graph = ConnectionsGraph::default();
    for node in &connections.nodes {
        graph.add_node(&node.id, &node.title, NodeKind::Note, node.is_center);
    }
    for tag in &connections.tags {
        graph.add_node(&tag.id, &tag.title, NodeKind::Tag, false);
    }
    for edge in &connections.edges {
        let center = &connections.center.id;
        let touches_center = edge.source == *center || edge.target == *center;
        let size = if touches_center { 1.0 } else { 0.75 };
        graph.add_edge(&edge.source, &edge.target, size);
    }
    for edge in &connections.tag_edges {
        graph.add_edge(&edge.tag_id, &edge.note_id, 0.7);
    }
    graph.dedupe_neighbors();
    lay_out_around_center(&mut graph);
    let centers: Vec<usize> = (0..graph.nodes.len())
        .filter(|node| graph.nodes[*node].is_center)
        .collect();
    graph.rank_nodes(LOCAL_SIZING, 1.0, NodeRank::Title, &centers);
    graph
}

use std::cmp::Reverse;
use std::collections::HashMap;

use indexmap::IndexSet;

use super::community_groups::{assign_tags, connected_groups, fold_tiny_groups, Owners};
use super::louvain::communities;
use super::random::hash_text;
use super::weighted_graph::WeightedGraph;
use crate::index::types::{SpaceConnectionKind, SpaceConnections};

const NOTE_LINK_WEIGHT: f64 = 2.5;
const RELATIONSHIP_WEIGHT: f64 = 4.0;
const TAG_WEIGHT_SCALE: f64 = 1.8;
const TAG_FREQUENCY_DISCOUNT: f64 = 0.72;
const LOUVAIN_RESOLUTION: f64 = 1.15;
const COMMUNITY_SEED: &str = "glyph-connections-communities";

pub(super) struct Communities<'a> {
    pub ids: Vec<&'a str>,
    pub graph: WeightedGraph,
    pub groups: Vec<Vec<usize>>,
    pub unlinked: Vec<usize>,
}

fn node_ids(connections: &SpaceConnections) -> (Vec<&str>, usize) {
    let mut ids: IndexSet<&str> = connections
        .nodes
        .iter()
        .map(|node| node.id.as_str())
        .collect();
    let first_tag = ids.len();
    ids.extend(connections.tags.iter().map(|tag| tag.id.as_str()));
    (ids.into_iter().collect(), first_tag)
}

fn weighted_graph(connections: &SpaceConnections, index: &HashMap<&str, usize>) -> WeightedGraph {
    let mut graph = WeightedGraph::with_order(index.len());
    let mut link = |left: &str, right: &str, weight: f64| {
        if let (Some(left), Some(right)) = (index.get(left), index.get(right)) {
            graph.add_weight(*left, *right, weight);
        }
    };
    for edge in &connections.edges {
        let weight = match edge.kind {
            SpaceConnectionKind::Relationship => RELATIONSHIP_WEIGHT,
            SpaceConnectionKind::Link => NOTE_LINK_WEIGHT,
        };
        link(&edge.from_id, &edge.to_id, weight * f64::from(edge.weight));
    }
    let note_counts: HashMap<&str, u32> = connections
        .tags
        .iter()
        .map(|tag| (tag.id.as_str(), tag.note_count))
        .collect();
    for edge in &connections.tag_edges {
        let count = note_counts.get(edge.tag_id.as_str()).copied().unwrap_or(1);
        let discount = f64::from(count.max(1)).powf(TAG_FREQUENCY_DISCOUNT);
        link(&edge.tag_id, &edge.note_id, TAG_WEIGHT_SCALE / discount);
    }
    graph
}

fn hub_first(members: &mut Vec<usize>, first_tag: usize, ids: &[&str], graph: &WeightedGraph) {
    let is_member: std::collections::HashSet<usize> = members.iter().copied().collect();
    let weight = |node: usize| -> f64 {
        graph
            .links(node)
            .filter(|(other, _)| is_member.contains(other))
            .map(|(_, weight)| weight)
            .sum()
    };
    let mut ranked: Vec<(f64, usize)> = members.iter().map(|node| (weight(*node), *node)).collect();
    ranked.sort_by(|left, right| {
        right
            .0
            .total_cmp(&left.0)
            .then_with(|| hash_text(ids[left.1]).cmp(&hash_text(ids[right.1])))
    });
    if let Some(hub) = ranked.iter().position(|(_, node)| *node < first_tag) {
        ranked[..=hub].rotate_right(1);
    }
    *members = ranked.into_iter().map(|(_, node)| node).collect();
}

impl<'a> Communities<'a> {
    pub fn detect(connections: &'a SpaceConnections) -> Self {
        let (ids, first_tag) = node_ids(connections);
        let index = ids
            .iter()
            .enumerate()
            .map(|(node, id)| (*id, node))
            .collect();
        let graph = weighted_graph(connections, &index);
        let mut owners: Owners = communities(&graph, LOUVAIN_RESOLUTION, COMMUNITY_SEED)
            .into_iter()
            .enumerate()
            .map(|(node, group)| (graph.degree(node) > 0).then_some(group))
            .collect();
        assign_tags(&mut owners, first_tag..ids.len(), &ids, &graph);
        let (mut groups, loose) = fold_tiny_groups(connected_groups(&owners, &ids, &graph), &graph);
        groups.sort_by_cached_key(|members| {
            let notes = members.iter().filter(|node| **node < first_tag).count();
            (
                Reverse(notes),
                Reverse(members.len()),
                hash_text(ids[members[0]]),
            )
        });
        if !loose.is_empty() {
            groups.push(loose);
        }
        for members in &mut groups {
            hub_first(members, first_tag, &ids, &graph);
        }
        let mut unlinked: Vec<usize> = (0..ids.len())
            .filter(|node| graph.degree(*node) == 0)
            .collect();
        unlinked.sort_by_key(|node| hash_text(ids[*node]));
        Self {
            ids,
            graph,
            groups,
            unlinked,
        }
    }
}

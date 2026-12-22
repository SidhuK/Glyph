mod cluster_layout;
mod communities;
mod community_groups;
mod force_atlas;
mod force_tree;
pub mod graph;
mod layout;
mod louvain;
mod noverlap;
mod random;
mod weighted_graph;

pub use graph::{
    local_connections_graph, space_connections_graph, ConnectionsEdge, ConnectionsGraph,
    ConnectionsNode, NodeKind, NodeRank,
};
pub use layout::{space_connections_layout, ConnectionsLayout};

use std::collections::{HashMap, HashSet};

use crate::index::types::SpaceConnections;

pub const LARGE_GRAPH_NOTES: usize = 5_000;

pub fn with_minimum_links(connections: &SpaceConnections, minimum: usize) -> SpaceConnections {
    if minimum == 0 {
        return connections.clone();
    }
    let mut neighbors: HashMap<&str, HashSet<&str>> = connections
        .nodes
        .iter()
        .map(|node| (node.id.as_str(), HashSet::new()))
        .collect();
    let links = connections
        .edges
        .iter()
        .filter(|edge| edge.from_id != edge.to_id)
        .flat_map(|edge| [(&edge.from_id, &edge.to_id), (&edge.to_id, &edge.from_id)]);
    let tag_links = connections
        .tag_edges
        .iter()
        .map(|edge| (&edge.note_id, &edge.tag_id));
    for (note, other) in links.chain(tag_links) {
        if let Some(linked) = neighbors.get_mut(note.as_str()) {
            linked.insert(other);
        }
    }
    let is_kept = |id: &str| {
        neighbors
            .get(id)
            .is_some_and(|linked| linked.len() >= minimum)
    };
    let mut kept = connections.clone();
    kept.nodes.retain(|node| is_kept(&node.id));
    kept.edges
        .retain(|edge| is_kept(&edge.from_id) && is_kept(&edge.to_id));
    kept.tag_edges.retain(|edge| is_kept(&edge.note_id));
    let tags: HashSet<&str> = kept
        .tag_edges
        .iter()
        .map(|edge| edge.tag_id.as_str())
        .collect();
    kept.tags.retain(|tag| tags.contains(tag.id.as_str()));
    kept
}

pub fn has_same_layout(left: &SpaceConnections, right: &SpaceConnections) -> bool {
    fn ids(connections: &SpaceConnections) -> impl Iterator<Item = &str> {
        let nodes = connections.nodes.iter().map(|node| node.id.as_str());
        nodes.chain(connections.tags.iter().map(|tag| tag.id.as_str()))
    }
    fn links(connections: &SpaceConnections) -> impl Iterator<Item = (&str, &str, u32, bool)> {
        let notes = connections.edges.iter().map(|edge| {
            let is_relationship =
                edge.kind == crate::index::types::SpaceConnectionKind::Relationship;
            (
                edge.from_id.as_str(),
                edge.to_id.as_str(),
                edge.weight,
                is_relationship,
            )
        });
        let tags = connections
            .tag_edges
            .iter()
            .map(|edge| (edge.tag_id.as_str(), edge.note_id.as_str(), 0, false));
        notes.chain(tags)
    }
    ids(left).eq(ids(right)) && links(left).eq(links(right))
}

#[cfg(test)]
mod tests;

use std::collections::HashMap;

use super::cluster_layout::{lay_out_clusters, NODE_SPACING};
use super::communities::Communities;
use super::random::random_unit;
use super::weighted_graph::{Bounds, Point};
use crate::index::types::SpaceConnections;

const UNLINKED_PITCH: f64 = NODE_SPACING * 1.4;
const UNLINKED_JITTER: f64 = 0.2;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConnectionsLayout {
    pub positions: HashMap<String, (f32, f32)>,
}

fn unlinked_positions(ids: &[&str], linked: Option<Bounds>) -> Vec<Point> {
    let width = linked.map_or(0.0, |bounds| bounds.width());
    let by_width = (width / UNLINKED_PITCH) as usize + 1;
    let square = (ids.len() as f64).sqrt().ceil() as usize;
    let columns = by_width.max(square).clamp(1, ids.len().max(1));
    let center = linked.map_or(0.0, |bounds| bounds.center().x);
    let top = linked.map_or(0.0, |bounds| bounds.min.y - UNLINKED_PITCH * 2.0);
    let left = center - (columns - 1) as f64 * UNLINKED_PITCH / 2.0;
    ids.iter()
        .enumerate()
        .map(|(index, id)| {
            let jitter = |salt| (random_unit(id, salt) - 0.5) * UNLINKED_JITTER;
            Point {
                x: left + ((index % columns) as f64 + jitter(3)) * UNLINKED_PITCH,
                y: top - ((index / columns) as f64 + jitter(4)) * UNLINKED_PITCH,
            }
        })
        .collect()
}

pub fn space_connections_layout(connections: &SpaceConnections) -> ConnectionsLayout {
    let communities = Communities::detect(connections);
    let linked = lay_out_clusters(&communities);
    let bounds = Bounds::of(linked.iter().map(|(_, point)| *point));
    let unlinked_ids: Vec<&str> = communities
        .unlinked
        .iter()
        .map(|node| communities.ids[*node])
        .collect();
    let unlinked = communities
        .unlinked
        .iter()
        .copied()
        .zip(unlinked_positions(&unlinked_ids, bounds));
    ConnectionsLayout {
        positions: linked
            .into_iter()
            .chain(unlinked)
            .map(|(node, point)| {
                (
                    communities.ids[node].to_string(),
                    (point.x as f32, point.y as f32),
                )
            })
            .collect(),
    }
}

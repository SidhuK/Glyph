use std::collections::BTreeMap;

use super::random::hash_text;
use super::weighted_graph::WeightedGraph;

const MIN_COMMUNITY_SIZE: usize = 3;

pub(super) type Owners = Vec<Option<usize>>;

fn best_linked_group(
    nodes: &[usize],
    owners: &Owners,
    graph: &WeightedGraph,
    skip: Option<usize>,
) -> Option<usize> {
    let mut weights: BTreeMap<usize, f64> = BTreeMap::new();
    for (other, weight) in nodes.iter().flat_map(|node| graph.links(*node)) {
        if let Some(group) = owners[other].filter(|group| Some(*group) != skip) {
            *weights.entry(group).or_default() += weight;
        }
    }
    weights
        .into_iter()
        .fold(
            None,
            |best: Option<(usize, f64)>, (group, weight)| match best {
                Some((_, best_weight)) if weight <= best_weight => best,
                _ => Some((group, weight)),
            },
        )
        .map(|(group, _)| group)
}

pub(super) fn assign_tags(
    owners: &mut Owners,
    tags: std::ops::Range<usize>,
    ids: &[&str],
    graph: &WeightedGraph,
) {
    let mut tags: Vec<usize> = tags.filter(|tag| owners[*tag].is_some()).collect();
    tags.sort_by_key(|tag| ids[*tag]);
    for tag in tags {
        if let Some(best) = best_linked_group(&[tag], owners, graph, None) {
            owners[tag] = Some(best);
        }
    }
}

pub(super) fn connected_groups(
    owners: &Owners,
    ids: &[&str],
    graph: &WeightedGraph,
) -> Vec<Vec<usize>> {
    let mut is_placed = vec![false; owners.len()];
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for first in 0..owners.len() {
        if is_placed[first] || owners[first].is_none() {
            continue;
        }
        is_placed[first] = true;
        let mut group = vec![first];
        let mut next = 0;
        while let Some(node) = group.get(next).copied() {
            next += 1;
            for (other, _) in graph.links(node) {
                if !is_placed[other] && owners[other] == owners[first] {
                    is_placed[other] = true;
                    group.push(other);
                }
            }
        }
        groups.push(group);
    }
    groups.sort_by_key(|group| (group.len(), hash_text(ids[group[0]])));
    groups
}

pub(super) fn fold_tiny_groups(
    mut groups: Vec<Vec<usize>>,
    graph: &WeightedGraph,
) -> (Vec<Vec<usize>>, Vec<usize>) {
    let mut owners: Owners = vec![None; graph.order()];
    for (group, members) in groups.iter().enumerate() {
        for node in members {
            owners[*node] = Some(group);
        }
    }
    let mut loose = Vec::new();
    for group in 0..groups.len() {
        if groups[group].is_empty() || groups[group].len() >= MIN_COMMUNITY_SIZE {
            continue;
        }
        let members = std::mem::take(&mut groups[group]);
        let target = best_linked_group(&members, &owners, graph, Some(group));
        for node in &members {
            owners[*node] = target;
        }
        match target {
            Some(target) => groups[target].extend(members),
            None => loose.extend(members),
        }
    }
    groups.retain(|group| !group.is_empty());
    (groups, loose)
}

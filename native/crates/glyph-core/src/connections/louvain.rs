use std::collections::VecDeque;

use super::random::SeededRandom;
use super::weighted_graph::WeightedGraph;

const TIE: f64 = 1e-10;

struct Level {
    links: Vec<Vec<(usize, f64)>>,
    loops: Vec<f64>,
    group: Vec<usize>,
    member_counts: Vec<usize>,
    group_weights: Vec<f64>,
    unused: Vec<usize>,
    resolution_per_weight: f64,
}

impl Level {
    fn new(links: Vec<Vec<(usize, f64)>>, loops: Vec<f64>, resolution_per_weight: f64) -> Self {
        let group_weights = links
            .iter()
            .zip(&loops)
            .map(|(links, own)| own + links.iter().map(|(_, weight)| weight).sum::<f64>())
            .collect();
        Self {
            group: (0..links.len()).collect(),
            member_counts: vec![1; links.len()],
            group_weights,
            unused: Vec::new(),
            links,
            loops,
            resolution_per_weight,
        }
    }

    fn weights_by_group(&self, node: usize) -> (f64, Vec<(usize, f64)>) {
        let mut total = 0.0;
        let mut weights: Vec<(usize, f64)> = Vec::new();
        for (other, weight) in &self.links[node] {
            total += weight;
            let group = self.group[*other];
            match weights.iter_mut().find(|(known, _)| *known == group) {
                Some((_, sum)) => *sum += weight,
                None => weights.push((group, *weight)),
            }
        }
        (total, weights)
    }

    fn best_group(&self, node: usize, weight: f64, by_group: &[(usize, f64)]) -> Option<usize> {
        let current = self.group[node];
        let own_link = by_group
            .iter()
            .find(|(group, _)| *group == current)
            .map_or(0.0, |(_, weight)| *weight);
        let penalty = weight * self.resolution_per_weight;
        let mut best = current;
        let mut best_gain = own_link - penalty * (self.group_weights[current] - weight);
        for (group, link) in by_group.iter().filter(|(group, _)| *group != current) {
            let gain = link - penalty * self.group_weights[*group];
            let is_better = if (gain - best_gain).abs() < TIE {
                best != current && *group > best
            } else {
                gain > best_gain
            };
            if is_better {
                best = *group;
                best_gain = gain;
            }
        }
        if best_gain >= 0.0 {
            return Some(best);
        }
        if self.member_counts[current] == 1 {
            Some(current)
        } else {
            None
        }
    }

    fn move_node(&mut self, node: usize, weight: f64, target: usize) {
        let current = self.group[node];
        self.group_weights[current] -= weight;
        self.group_weights[target] += weight;
        self.member_counts[current] -= 1;
        self.member_counts[target] += 1;
        self.group[node] = target;
        if self.member_counts[current] == 0 {
            self.unused.push(current);
        }
    }

    fn settle(&mut self, random: &mut SeededRandom) -> bool {
        let order = self.links.len();
        let start = random.index(order);
        let mut queue: VecDeque<usize> = (0..order).map(|step| (start + step) % order).collect();
        let mut is_queued = vec![true; order];
        let mut has_moved = false;
        while let Some(node) = queue.pop_front() {
            is_queued[node] = false;
            let (link_weight, by_group) = self.weights_by_group(node);
            let weight = link_weight + self.loops[node];
            let target = match self.best_group(node, weight, &by_group) {
                Some(target) if target == self.group[node] => continue,
                Some(target) => target,
                None => match self.unused.pop() {
                    Some(empty) => empty,
                    None => continue,
                },
            };
            self.move_node(node, weight, target);
            has_moved = true;
            for (other, _) in &self.links[node] {
                if self.group[*other] != target && !is_queued[*other] {
                    is_queued[*other] = true;
                    queue.push_back(*other);
                }
            }
        }
        has_moved
    }

    fn merged(&self) -> (Self, Vec<usize>) {
        let mut labels = vec![usize::MAX; self.links.len()];
        let mut count = 0;
        let merged_group: Vec<usize> = self
            .group
            .iter()
            .map(|group| {
                if labels[*group] == usize::MAX {
                    labels[*group] = count;
                    count += 1;
                }
                labels[*group]
            })
            .collect();
        let mut loops = vec![0.0; count];
        let mut links = vec![std::collections::BTreeMap::<usize, f64>::new(); count];
        for (node, group) in merged_group.iter().enumerate() {
            loops[*group] += self.loops[node];
            for (other, weight) in &self.links[node] {
                let target = merged_group[*other];
                if target == *group {
                    loops[*group] += weight;
                } else {
                    *links[*group].entry(target).or_default() += weight;
                }
            }
        }
        let links = links
            .into_iter()
            .map(|links| links.into_iter().collect())
            .collect();
        (
            Self::new(links, loops, self.resolution_per_weight),
            merged_group,
        )
    }
}

pub(super) fn communities(graph: &WeightedGraph, resolution: f64, seed: &str) -> Vec<usize> {
    let mut assignment: Vec<usize> = (0..graph.order()).collect();
    let total: f64 = graph.edges.iter().map(|edge| edge.weight).sum();
    if total <= 0.0 {
        return assignment;
    }
    let mut random = SeededRandom::new(seed);
    let links = (0..graph.order())
        .map(|node| graph.links(node).collect())
        .collect();
    let mut level = Level::new(links, vec![0.0; graph.order()], resolution / (2.0 * total));
    while level.settle(&mut random) {
        let (merged, group) = level.merged();
        for community in &mut assignment {
            *community = group[*community];
        }
        level = merged;
    }
    assignment
}

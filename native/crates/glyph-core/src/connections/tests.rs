use super::*;
use crate::index::types::{
    LocalConnectionsEdge, LocalConnectionsNode, LocalNoteConnections, SpaceConnectionKind,
    SpaceConnectionsEdge, SpaceConnectionsNode, SpaceConnectionsTagEdge, SpaceConnectionsTagNode,
};

fn connections(notes: usize, edges: &[(usize, usize)], tagged: &[usize]) -> SpaceConnections {
    let id = |note: usize| format!("note-{note}.md");
    SpaceConnections {
        nodes: (0..notes)
            .map(|note| SpaceConnectionsNode {
                id: id(note),
                title: format!("Note {note}"),
            })
            .collect(),
        edges: edges
            .iter()
            .map(|(from, to)| SpaceConnectionsEdge {
                from_id: id(*from),
                to_id: id(*to),
                kind: SpaceConnectionKind::Link,
                weight: 1,
            })
            .collect(),
        tags: vec![SpaceConnectionsTagNode {
            id: "tag:work".to_string(),
            title: "work".to_string(),
            note_count: tagged.len() as u32,
        }],
        tag_edges: tagged
            .iter()
            .map(|note| SpaceConnectionsTagEdge {
                tag_id: "tag:work".to_string(),
                note_id: id(*note),
            })
            .collect(),
    }
}

fn two_cliques(size: usize) -> Vec<(usize, usize)> {
    let clique = |start: usize| {
        (start..start + size)
            .flat_map(move |left| (left + 1..start + size).map(move |right| (left, right)))
    };
    clique(0).chain(clique(size)).chain([(0, size)]).collect()
}

fn distance(layout: &ConnectionsLayout, left: usize, right: usize) -> f32 {
    let at = |note: usize| layout.positions[&format!("note-{note}.md")];
    let ((left_x, left_y), (right_x, right_y)) = (at(left), at(right));
    (left_x - right_x).hypot(left_y - right_y)
}

#[test]
fn separate_groups_of_notes_get_their_own_place() {
    let space = connections(14, &two_cliques(6), &[1, 2]);
    let found = communities::Communities::detect(&space);
    assert_eq!(found.groups.len(), 2);
    let tag = found.ids.iter().position(|id| *id == "tag:work").unwrap();
    let with_tag = found.groups.iter().find(|group| group.contains(&tag));
    assert!(with_tag.is_some_and(|group| group.contains(&1)));
    assert_eq!(found.unlinked.len(), 2);

    let layout = space_connections_layout(&space);
    assert_eq!(layout.positions.len(), 15);
    assert!(layout
        .positions
        .values()
        .all(|(x, y)| x.is_finite() && y.is_finite()));
    let widest = (1..6)
        .map(|note| distance(&layout, 0, note))
        .fold(0.0, f32::max);
    assert!((7..12).all(|note| distance(&layout, 1, note) > widest * 0.5));
    let lowest_linked = (0..12)
        .map(|note| layout.positions[&format!("note-{note}.md")].1)
        .fold(f32::INFINITY, f32::min);
    assert!(layout.positions["note-12.md"].1 < lowest_linked);
    assert_eq!(layout, space_connections_layout(&space));
}

#[test]
fn a_large_group_is_laid_out_without_overlaps_collapsing() {
    let edges: Vec<(usize, usize)> = (1..1_200).map(|note| (note, note / 3)).collect();
    let layout = space_connections_layout(&connections(1_200, &edges, &[]));
    let mut spots: Vec<(i64, i64)> = layout
        .positions
        .values()
        .map(|(x, y)| ((x * 100.0) as i64, (y * 100.0) as i64))
        .collect();
    spots.sort_unstable();
    spots.dedup();
    assert!(spots.len() > 1_150, "{}", spots.len());
}

#[test]
fn ranks_searches_and_finds_paths() {
    let space = connections(5, &[(0, 1), (1, 2), (2, 1), (2, 3)], &[4]);
    let graph = space_connections_graph(&space, &space_connections_layout(&space));
    assert_eq!(graph.nodes[1].degree, 2);
    assert_eq!(graph.nodes[1].rank, NodeRank::Hub);
    assert!(graph.nodes[0].is_linked);
    assert!(!graph.nodes[4].is_linked);
    assert_eq!(graph.nodes[5].label(), "#work");
    assert_eq!(graph.shortest_path(3, 0), Some(vec![3, 2, 1, 0]));
    assert_eq!(graph.shortest_path(3, 4), None);
    assert_eq!(graph.search("NOTE 3"), Some(HashSet::from([3])));
    assert_eq!(graph.search(" "), None);
}

#[test]
fn hides_notes_with_too_few_links() {
    let space = connections(5, &[(0, 1), (1, 2), (2, 0), (2, 3)], &[3, 4]);
    let kept = with_minimum_links(&space, 2);
    assert_eq!(kept.nodes.len(), 4);
    assert_eq!(kept.edges.len(), 4);
    assert_eq!(kept.tag_edges.len(), 1);
    assert_eq!(with_minimum_links(&space, 3).tags.len(), 0);
    assert!(has_same_layout(&space, &with_minimum_links(&space, 0)));
    assert!(!has_same_layout(&space, &kept));
}

#[test]
fn local_notes_spread_around_the_center() {
    let node = |id: &str| LocalConnectionsNode {
        id: id.to_string(),
        title: String::new(),
        is_center: id == "center.md",
    };
    let edge = |target: &str| LocalConnectionsEdge {
        source: "center.md".to_string(),
        target: target.to_string(),
    };
    let graph = local_connections_graph(&LocalNoteConnections {
        center: node("center.md"),
        nodes: vec![node("center.md"), node("a.md"), node("b.md")],
        edges: vec![edge("a.md"), edge("b.md")],
        tags: Vec::new(),
        tag_edges: Vec::new(),
    });
    assert_eq!(graph.nodes[0].rank, NodeRank::Hub);
    assert_eq!(graph.nodes[1].title, "a.md");
    assert!(graph.nodes[1].x.is_finite());
    assert_ne!(
        (graph.nodes[1].x, graph.nodes[1].y),
        (graph.nodes[2].x, graph.nodes[2].y)
    );
}

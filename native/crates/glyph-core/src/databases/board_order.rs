use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use super::board::{BoardLane, EMPTY_LANE_ID};
use super::types::DatabaseRow;

pub type CardOrder = BTreeMap<String, Vec<String>>;

pub struct CardMove<'a> {
    pub note_path: &'a str,
    pub target_lane: &'a str,
    pub before_note: Option<&'a str>,
    pub source_lanes: Option<&'a [String]>,
}

pub fn order_lanes(lanes: Vec<BoardLane>, saved_order: &[String]) -> Vec<BoardLane> {
    let position = |id: &str| {
        if id == EMPTY_LANE_ID {
            usize::MAX
        } else {
            saved_order
                .iter()
                .position(|saved| saved == id)
                .unwrap_or(saved_order.len())
        }
    };
    let mut lanes = lanes;
    lanes.sort_by_key(|lane| position(&lane.id));
    lanes
}

pub fn order_rows(rows: &mut [Arc<DatabaseRow>], saved: &[String]) {
    let positions: HashMap<&str, usize> = saved
        .iter()
        .enumerate()
        .rev()
        .map(|(index, path)| (path.as_str(), index))
        .collect();
    rows.sort_by_key(|row| {
        positions
            .get(row.note_path.as_str())
            .copied()
            .unwrap_or(saved.len())
    });
}

pub fn order_cards(lanes: &mut [BoardLane], order: &CardOrder) {
    for lane in lanes {
        if let Some(saved) = order.get(&lane.id) {
            order_rows(&mut lane.rows, saved);
        }
    }
}

pub fn loaded_cards(lanes: &[BoardLane]) -> CardOrder {
    lanes
        .iter()
        .map(|lane| {
            let paths = lane.rows.iter().map(|row| row.note_path.clone()).collect();
            (lane.id.clone(), paths)
        })
        .collect()
}

pub fn move_card(saved: &CardOrder, loaded: &CardOrder, request: &CardMove) -> CardOrder {
    let CardMove {
        note_path,
        target_lane,
        before_note,
        source_lanes,
    } = *request;
    let leaves = |lane: &String| match source_lanes {
        Some(lanes) => lanes.contains(lane),
        None => loaded
            .get(lane)
            .is_some_and(|rows| rows.iter().any(|path| path == note_path)),
    };
    let loaded_paths: HashSet<&String> = loaded.values().flatten().collect();
    let mut next = CardOrder::new();
    for lane in saved.keys().chain(loaded.keys()) {
        if next.contains_key(lane) {
            continue;
        }
        let known = loaded.get(lane).map(Vec::as_slice).unwrap_or_default();
        let previous = saved.get(lane).map(Vec::as_slice).unwrap_or_default();
        let known_paths: HashSet<&String> = known.iter().collect();
        let previous_paths: HashSet<&String> = previous.iter().collect();
        let is_removed = leaves(lane);
        let order = previous
            .iter()
            .filter(|path| known_paths.contains(path) || !loaded_paths.contains(path))
            .chain(known.iter().filter(|path| !previous_paths.contains(path)))
            .filter(|path| !is_removed || path.as_str() != note_path)
            .cloned()
            .collect();
        next.insert(lane.clone(), order);
    }
    let target = next.entry(target_lane.to_string()).or_default();
    target.retain(|path| path != note_path);
    let index = before_note
        .and_then(|before| target.iter().position(|path| path == before))
        .unwrap_or(target.len());
    target.insert(index, note_path.to_string());
    next.retain(|_, order| !order.is_empty());
    next
}

pub fn move_lane(
    shown: &[String],
    lane: &str,
    target_index: usize,
    saved: &[String],
) -> Vec<String> {
    let mut shown: Vec<&String> = shown.iter().filter(|id| *id != EMPTY_LANE_ID).collect();
    let mut seen = HashSet::new();
    let all: Vec<&String> = saved
        .iter()
        .chain(shown.iter().copied())
        .filter(|id| *id != EMPTY_LANE_ID && seen.insert(id.as_str()))
        .collect();
    let Some(source) = shown.iter().position(|id| *id == lane) else {
        return all.into_iter().cloned().collect();
    };
    let shown_ids: HashSet<&String> = shown.iter().copied().collect();
    let moved = shown.remove(source);
    shown.insert(target_index.min(shown.len()), moved);
    let mut next_shown = shown.into_iter();
    all.into_iter()
        .map(|id| {
            if shown_ids.contains(id) {
                next_shown.next().unwrap_or(id)
            } else {
                id
            }
        })
        .cloned()
        .collect()
}

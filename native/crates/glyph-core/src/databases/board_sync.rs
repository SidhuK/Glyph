use std::collections::HashSet;

use super::board::EMPTY_LANE_ID;
use super::board_order::CardOrder;

pub fn merge_lane_order(saved: &[String], shown: &[String]) -> Vec<String> {
    let known: HashSet<&String> = saved.iter().collect();
    saved
        .iter()
        .chain(shown.iter().filter(|lane| !known.contains(lane)))
        .filter(|lane| *lane != EMPTY_LANE_ID)
        .cloned()
        .collect()
}

pub fn merge_card_order(saved: &CardOrder, shown: &CardOrder, is_complete: bool) -> CardOrder {
    let loaded: HashSet<&String> = shown.values().flatten().collect();
    let lanes = saved
        .keys()
        .chain(shown.keys().filter(|lane| !saved.contains_key(*lane)));
    let merged = lanes.map(|lane| {
        let shown = shown.get(lane).map(Vec::as_slice).unwrap_or_default();
        let saved = saved.get(lane).map(Vec::as_slice).unwrap_or_default();
        let (here, known): (HashSet<&String>, HashSet<&String>) =
            (shown.iter().collect(), saved.iter().collect());
        let kept = saved
            .iter()
            .filter(|path| here.contains(path) || (!is_complete && !loaded.contains(path)));
        let added = shown.iter().filter(|path| !known.contains(path));
        (lane.clone(), kept.chain(added).cloned().collect::<Vec<_>>())
    });
    merged.filter(|(_, cards)| !cards.is_empty()).collect()
}

pub fn rename_in_lane_order(order: &[String], from: &str, to: &str, keeps: bool) -> Vec<String> {
    order
        .iter()
        .filter(|lane| *lane != to)
        .flat_map(|lane| match (lane == from, keeps) {
            (true, true) => vec![from.to_string(), to.to_string()],
            (true, false) => vec![to.to_string()],
            (false, _) => vec![lane.clone()],
        })
        .collect()
}

pub fn rename_in_card_order(
    order: &CardOrder,
    from: &str,
    to: &str,
    moved: &[String],
) -> CardOrder {
    let moved: HashSet<&String> = moved.iter().collect();
    let cards = order.get(from).cloned().unwrap_or_default();
    let (moved, kept): (Vec<_>, Vec<_>) = cards.into_iter().partition(|path| moved.contains(path));
    let mut next = order.clone();
    for (lane, cards) in [(to, moved), (from, kept)] {
        match cards.is_empty() {
            true => next.remove(lane),
            false => next.insert(lane.to_string(), cards),
        };
    }
    next
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    fn order(lanes: &[(&str, &[&str])]) -> CardOrder {
        lanes
            .iter()
            .map(|(lane, cards)| (lane.to_string(), list(cards)))
            .collect()
    }

    #[test]
    fn new_lanes_follow_the_saved_ones() {
        let shown = list(&["Doing", EMPTY_LANE_ID, "New"]);
        let merged = merge_lane_order(&list(&["Done", "Doing"]), &shown);
        assert_eq!(merged, ["Done", "Doing", "New"]);
    }

    #[test]
    fn unloaded_cards_stay_until_every_card_is_known() {
        let saved = order(&[("A", &["far", "one", "two"]), ("B", &["gone"])]);
        let shown = order(&[("A", &["one", "new"]), ("C", &["two"])]);
        assert_eq!(
            merge_card_order(&saved, &shown, false),
            order(&[
                ("A", &["far", "one", "new"]),
                ("B", &["gone"]),
                ("C", &["two"])
            ])
        );
        assert_eq!(
            merge_card_order(&saved, &shown, true),
            order(&[("A", &["one", "new"]), ("C", &["two"])])
        );
    }

    #[test]
    fn a_renamed_lane_takes_the_old_place_unless_cards_stayed() {
        let lanes = list(&["A", "B", "C"]);
        assert_eq!(
            rename_in_lane_order(&lanes, "B", "D", false),
            ["A", "D", "C"]
        );
        assert_eq!(
            rename_in_lane_order(&lanes, "B", "C", true),
            ["A", "B", "C"]
        );
        let cards = order(&[("B", &["one", "two"]), ("C", &["old"])]);
        assert_eq!(
            rename_in_card_order(&cards, "B", "D", &list(&["two"])),
            order(&[("B", &["one"]), ("C", &["old"]), ("D", &["two"])])
        );
    }
}

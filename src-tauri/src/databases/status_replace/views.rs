use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::notes::properties::is_status_key;

use super::super::sort_rank::status_id;
use super::super::types::{DatabaseDefinition, DatabaseFilter, DatabaseViewDefinition};
use super::Replacements;

#[derive(Serialize, Deserialize)]
pub(super) struct DatabaseStatusUndo {
    previous: DatabaseDefinition,
    replaced_updated_at: String,
}

fn is_status_column(column_id: &str) -> bool {
    column_id
        .strip_prefix("property:")
        .is_some_and(is_status_key)
}

fn keeps_old_status(filter: &DatabaseFilter) -> bool {
    matches!(
        filter.operator.as_str(),
        "not_equals" | "contains" | "not_contains" | "starts_with" | "ends_with"
    )
}

fn replacement_for<'a>(value: &str, replacements: &'a Replacements) -> Option<&'a String> {
    status_id(value).and_then(|id| replacements.get(&id))
}

fn merge_card_lanes(cards: &mut BTreeMap<String, Vec<String>>, replacements: &Replacements) {
    let old_lanes = cards
        .keys()
        .filter_map(|lane| Some((lane.clone(), replacement_for(lane, replacements)?.clone())))
        .collect::<Vec<_>>();
    for (old_lane, new_lane) in old_lanes {
        let moved = cards.remove(&old_lane).unwrap_or_default();
        let target = cards.entry(new_lane).or_default();
        for path in moved {
            if !target.contains(&path) {
                target.push(path);
            }
        }
    }
}

fn replace_view_statuses(view: &mut DatabaseViewDefinition, replacements: &Replacements) {
    for filter in &mut view.filters {
        if filter.operator != "equals" || !is_status_column(&filter.column_id) {
            continue;
        }
        let replacement = filter
            .value_text
            .as_deref()
            .and_then(|text| replacement_for(text, replacements));
        if let Some(replacement) = replacement {
            filter.value_text = Some(replacement.clone());
        }
    }
    for (column_id, lanes) in &mut view.board_lane_order {
        if !is_status_column(column_id) {
            continue;
        }
        let mut next = Vec::new();
        for lane in lanes.drain(..) {
            let lane = replacement_for(&lane, replacements)
                .cloned()
                .unwrap_or(lane);
            if !next.contains(&lane) {
                next.push(lane);
            }
        }
        *lanes = next;
    }
    for (column_id, cards) in &mut view.board_card_order {
        if is_status_column(column_id) {
            merge_card_lanes(cards, replacements);
        }
    }
}

pub(super) fn replace_database_statuses(
    database: &mut DatabaseDefinition,
    replacements: &Replacements,
) -> Result<Option<DatabaseStatusUndo>, String> {
    let previous = database.clone();
    for view in &mut database.views {
        replace_view_statuses(view, replacements);
    }
    let before = serde_json::to_value(&previous).map_err(|e| e.to_string())?;
    let after = serde_json::to_value(&*database).map_err(|e| e.to_string())?;
    if before == after {
        return Ok(None);
    }
    database.updated_at = chrono::Utc::now().to_rfc3339();
    Ok(Some(DatabaseStatusUndo {
        previous,
        replaced_updated_at: database.updated_at.clone(),
    }))
}

pub(super) fn restore_database(
    databases: &mut [DatabaseDefinition],
    undo: DatabaseStatusUndo,
) -> Option<String> {
    let current = databases
        .iter_mut()
        .find(|database| database.id == undo.previous.id)?;
    if current.updated_at != undo.replaced_updated_at {
        return Some(current.name.clone());
    }
    *current = DatabaseDefinition {
        pinned: current.pinned,
        updated_at: chrono::Utc::now().to_rfc3339(),
        ..undo.previous
    };
    None
}

pub(super) fn views_keeping_status(
    databases: &[DatabaseDefinition],
    old_status_id: &str,
) -> Vec<String> {
    let mut keeping = Vec::new();
    for database in databases {
        for view in &database.views {
            let keeps = view.filters.iter().any(|filter| {
                keeps_old_status(filter)
                    && is_status_column(&filter.column_id)
                    && filter.value_text.as_deref().and_then(status_id).as_deref()
                        == Some(old_status_id)
            });
            if keeps {
                keeping.push(format!("{} › {}", database.name, view.name));
            }
        }
    }
    keeping
}

use std::collections::HashSet;
use std::sync::Arc;

use indexmap::IndexMap;

use super::types::{DatabaseColumn, DatabaseRow};
use crate::dates::parse_timestamp;
use crate::note_properties::tag_icons::ascii_tag_key;
use crate::note_properties::workflow::{PRIORITY, STATUS};
use crate::text_order::compare_natural;

pub const EMPTY_LANE_ID: &str = "__empty__";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaneState {
    Open,
    Done,
    Archived,
}

#[derive(Clone, Debug)]
pub struct BoardLane {
    pub id: String,
    pub label: String,
    pub rows: Vec<Arc<DatabaseRow>>,
    pub state: LaneState,
}

#[derive(Clone, Debug)]
pub struct RowGroup {
    pub id: String,
    pub label: String,
    pub rows: Vec<Arc<DatabaseRow>>,
}

impl DatabaseColumn {
    pub fn holds_many_lanes(&self) -> bool {
        self.is_tags() || self.has_kind("multi_select")
    }

    pub fn can_group_board(&self) -> bool {
        let suits_lanes = !["relation", "url", "date"]
            .iter()
            .any(|kind| self.has_kind(kind));
        self.column_type == "tags" || (self.is_property() && suits_lanes)
    }

    pub fn can_group_table(&self) -> bool {
        self.column_type == "tags" || self.is_property()
    }

    pub fn can_manage_lanes(&self) -> bool {
        self.is_property() && (self.has_kind("status") || self.has_kind("multi_select"))
    }

    pub fn empty_lane_label(&self) -> String {
        if self.is_tags() {
            return "No tags yet".to_string();
        }
        match self.property_kind.as_deref() {
            Some("status") => "No status yet".to_string(),
            Some("priority") => "No priority yet".to_string(),
            Some("checkbox") => "Not set yet".to_string(),
            _ if self.label.trim().is_empty() => "No value yet".to_string(),
            _ => format!("No {} yet", self.label.trim().to_lowercase()),
        }
    }

    pub fn lane_label(&self, lane_id: &str) -> String {
        if lane_id == EMPTY_LANE_ID {
            return self.empty_lane_label();
        }
        match self.property_kind.as_deref() {
            Some("checkbox") if lane_id == "true" => "Checked",
            Some("checkbox") => "Unchecked",
            Some("status") => STATUS.label(lane_id),
            Some("priority") => PRIORITY.label(lane_id),
            _ => lane_id,
        }
        .to_string()
    }

    fn lane_state(&self, lane_id: &str) -> LaneState {
        if self.has_kind("checkbox") && lane_id == "true" {
            return LaneState::Done;
        }
        if !self.has_kind("status") {
            return LaneState::Open;
        }
        match STATUS.option(lane_id).map(|option| option.id) {
            Some("archived" | "canceled") => LaneState::Archived,
            Some("done") => LaneState::Done,
            _ => LaneState::Open,
        }
    }

    pub fn lane_id_for_value(&self, value: &str) -> Option<String> {
        let value = value.trim();
        if value.is_empty() {
            return None;
        }
        Some(if self.is_tags() {
            ascii_tag_key(value).unwrap_or_else(|| value.to_string())
        } else if self.has_kind("status") {
            STATUS.label(value).to_string()
        } else if self.has_kind("priority") {
            PRIORITY.label(value).to_string()
        } else {
            value.to_string()
        })
    }

    pub fn lane_ids(&self, row: &DatabaseRow) -> Vec<String> {
        let cell = self.cell_value(row);
        let mut lanes: Vec<String> = Vec::new();
        if self.holds_many_lanes() {
            let mut seen = HashSet::new();
            lanes.extend(
                cell.value_list
                    .iter()
                    .filter_map(|value| self.lane_id_for_value(value))
                    .filter(|lane| seen.insert(lane.clone())),
            );
        } else if cell.kind == "checkbox" {
            lanes.extend(cell.value_bool.map(|value| value.to_string()));
        } else {
            lanes.extend(self.lane_id_for_value(cell.value_text.as_deref().unwrap_or_default()));
        }
        if lanes.is_empty() {
            lanes.push(EMPTY_LANE_ID.to_string());
        }
        lanes
    }

    pub fn first_lane_id(&self, row: &DatabaseRow) -> String {
        self.lane_ids(row).swap_remove(0)
    }
}

fn sort_by_recent_update(rows: Vec<Arc<DatabaseRow>>) -> Vec<Arc<DatabaseRow>> {
    let dated = rows
        .into_iter()
        .map(|row| (parse_timestamp(&row.updated), row));
    let mut dated: Vec<_> = dated.collect();
    dated.sort_by(|(left_updated, left), (right_updated, right)| {
        right_updated
            .cmp(left_updated)
            .then_with(|| compare_natural(&left.note_path, &right.note_path))
    });
    dated.into_iter().map(|(_, row)| row).collect()
}

pub fn board_lanes(
    rows: &[Arc<DatabaseRow>],
    column: &DatabaseColumn,
    configured_lane_ids: &[String],
) -> Vec<BoardLane> {
    let is_checkbox = column.has_kind("checkbox");
    let mut lanes: IndexMap<String, Vec<Arc<DatabaseRow>>> = IndexMap::new();
    if is_checkbox {
        lanes.extend(["false", "true"].map(|id| (id.to_string(), Vec::new())));
    } else if column.can_manage_lanes() {
        lanes.extend(
            configured_lane_ids
                .iter()
                .map(|id| (id.clone(), Vec::new())),
        );
    }
    for row in rows {
        for lane in column.lane_ids(row) {
            lanes.entry(lane).or_default().push(row.clone());
        }
    }
    let empty_rows = lanes.shift_remove(EMPTY_LANE_ID).unwrap_or_default();
    lanes
        .into_iter()
        .chain([(EMPTY_LANE_ID.to_string(), empty_rows)])
        .map(|(id, rows)| BoardLane {
            label: column.lane_label(&id),
            state: column.lane_state(&id),
            id,
            rows: sort_by_recent_update(rows),
        })
        .collect()
}

pub fn row_groups(rows: &[Arc<DatabaseRow>], column: &DatabaseColumn) -> Vec<RowGroup> {
    let mut groups: IndexMap<String, Vec<Arc<DatabaseRow>>> = IndexMap::new();
    for row in rows {
        let lane = column.first_lane_id(row);
        groups.entry(lane).or_default().push(row.clone());
    }
    let mut groups: Vec<RowGroup> = groups
        .into_iter()
        .map(|(id, rows)| RowGroup {
            label: column.lane_label(&id),
            id,
            rows,
        })
        .collect();
    groups.sort_by(|left, right| {
        let is_empty = |group: &RowGroup| group.id == EMPTY_LANE_ID;
        let urgency = |group: &RowGroup| {
            column
                .has_kind("priority")
                .then(|| PRIORITY.rank(&group.id))
                .flatten()
        };
        is_empty(left)
            .cmp(&is_empty(right))
            .then_with(|| urgency(right).cmp(&urgency(left)))
            .then_with(|| compare_natural(&left.label, &right.label))
    });
    groups
}

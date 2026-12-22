use std::collections::HashSet;

use super::board::EMPTY_LANE_ID;
use super::types::{DatabaseCellValue, DatabaseColumn, DatabaseRow};
use crate::note_properties::tag_icons::ascii_tag_key;

fn tag_value(value: &str) -> String {
    ascii_tag_key(value).unwrap_or_else(|| value.trim().to_string())
}

fn unique(values: impl Iterator<Item = String>) -> Vec<String> {
    let mut seen = HashSet::new();
    values
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty() && seen.insert(value.clone()))
        .collect()
}

impl DatabaseColumn {
    pub fn lane_value(&self, lane_id: &str) -> DatabaseCellValue {
        let is_empty = lane_id == EMPTY_LANE_ID;
        if self.has_kind("checkbox") {
            return DatabaseCellValue::checkbox((!is_empty).then_some(lane_id == "true"));
        }
        let kind = self.property_kind.as_deref().unwrap_or("text");
        let text = if is_empty {
            String::new()
        } else {
            self.lane_label(lane_id)
        };
        DatabaseCellValue::text(kind, text)
    }

    pub fn value_for_new_card(&self, lane_id: &str) -> Option<DatabaseCellValue> {
        if lane_id == EMPTY_LANE_ID {
            return None;
        }
        Some(if self.is_tags() {
            let kind = self.property_kind.as_deref().unwrap_or("tags");
            DatabaseCellValue::list(kind, vec![tag_value(lane_id)])
        } else if self.has_kind("multi_select") {
            DatabaseCellValue::list("multi_select", vec![lane_id.to_string()])
        } else {
            self.lane_value(lane_id)
        })
    }

    pub fn value_after_drop(
        &self,
        row: &DatabaseRow,
        lane_id: &str,
        source_lane: Option<&str>,
    ) -> DatabaseCellValue {
        if !self.holds_many_lanes() {
            return self.lane_value(lane_id);
        }
        let cell = self.cell_value(row);
        let values = if lane_id == EMPTY_LANE_ID {
            Vec::new()
        } else if self.is_tags() {
            unique(
                cell.value_list
                    .iter()
                    .map(String::as_str)
                    .chain([lane_id])
                    .map(tag_value),
            )
        } else {
            unique(
                cell.value_list
                    .into_iter()
                    .filter(|value| Some(value.as_str()) != source_lane)
                    .chain([lane_id.to_string()]),
            )
        };
        DatabaseCellValue::list(&cell.kind, values)
    }
}

use super::types::{DatabaseColumn, DatabaseFilter, DatabasePropertyOption};
use crate::string_enum::string_enum;

string_enum! {
    pub enum FilterPresetId {
        StatusNotDone => "status-not-done",
        DueOverdue => "due-overdue",
        DueThisWeek => "due-this-week",
        PriorityHigh => "priority-high",
        OwnerMe => "owner-me",
        HasBlockedTasks => "has-blocked-tasks",
        ProjectActive => "project-active",
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FilterPreset {
    pub id: FilterPresetId,
    pub label: &'static str,
    pub missing_property: &'static str,
    pub target: Option<(DatabaseColumn, DatabaseFilter)>,
}

const STATUS_NAMES: &[&str] = &["status", "state", "stage"];
const PROJECT_STATUS_NAMES: &[&str] = &["project status", "status", "state", "stage"];
const DUE_NAMES: &[&str] = &["due date", "due", "deadline"];
const PRIORITY_NAMES: &[&str] = &["priority", "prio"];
const OWNER_NAMES: &[&str] = &["owner", "owners", "assignee", "assignees"];
const BLOCKED_NAMES: &[&str] = &["blocked tasks", "blocked", "blockers"];
const STATUS_KINDS: &[&str] = &["status", "text"];
const DUE_KINDS: &[&str] = &["date", "datetime", "text"];

fn preset_key(value: &str) -> String {
    value
        .to_lowercase()
        .replace(['_', '-'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_named(value: &str, names: &[&str]) -> bool {
    names.contains(&preset_key(value).as_str())
}

struct Properties<'a> {
    columns: &'a [DatabaseColumn],
    available: &'a [DatabasePropertyOption],
}

impl Properties<'_> {
    fn named(&self, names: &[&str], kinds: Option<&[&str]>) -> Option<DatabaseColumn> {
        let suits = |kind: &str| kinds.is_none_or(|kinds| kinds.contains(&kind));
        let column = |accepts: &dyn Fn(&str) -> bool| {
            self.columns.iter().find(|column| {
                let key = column.property_key.as_deref().unwrap_or_default();
                column.is_property()
                    && [key, &column.label, &column.id]
                        .iter()
                        .any(|value| is_named(value, names))
                    && accepts(column.property_kind.as_deref().unwrap_or_default())
            })
        };
        let property = |accepts: &dyn Fn(&str) -> bool| {
            self.available
                .iter()
                .find(|option| is_named(&option.key, names) && accepts(&option.kind))
        };
        let is_status = |kind: &str| kind == "status";
        column(&suits)
            .or_else(|| column(&is_status))
            .cloned()
            .or_else(|| {
                property(&suits)
                    .or_else(|| property(&is_status))
                    .map(DatabaseColumn::hidden_for_property)
            })
    }

    fn status(&self) -> Option<DatabaseColumn> {
        self.columns
            .iter()
            .find(|column| column.is_status())
            .cloned()
            .or_else(|| self.named(STATUS_NAMES, Some(STATUS_KINDS)))
    }

    fn column_for(&self, id: FilterPresetId) -> Option<DatabaseColumn> {
        match id {
            FilterPresetId::StatusNotDone => self.status(),
            FilterPresetId::DueOverdue | FilterPresetId::DueThisWeek => {
                self.named(DUE_NAMES, Some(DUE_KINDS))
            }
            FilterPresetId::PriorityHigh => self.named(PRIORITY_NAMES, None),
            FilterPresetId::OwnerMe => self.named(OWNER_NAMES, None),
            FilterPresetId::HasBlockedTasks => self.named(BLOCKED_NAMES, None),
            FilterPresetId::ProjectActive => self
                .named(PROJECT_STATUS_NAMES, Some(STATUS_KINDS))
                .or_else(|| self.status()),
        }
    }
}

fn text_filter(column: &DatabaseColumn, operator: &str, value: &str) -> DatabaseFilter {
    DatabaseFilter {
        column_id: column.id.clone(),
        operator: operator.to_string(),
        value_text: Some(value.to_string()),
        value_bool: None,
        value_list: vec![value.to_string()],
    }
}

fn filter_for(id: FilterPresetId, column: &DatabaseColumn) -> DatabaseFilter {
    let kind = column.property_kind.as_deref().unwrap_or_default();
    let date_range = |value: &str| DatabaseFilter {
        value_list: Vec::new(),
        ..text_filter(column, "within_last_7_days", value)
    };
    match (id, kind) {
        (FilterPresetId::StatusNotDone, _) => text_filter(column, "not_equals", "Done"),
        (FilterPresetId::DueOverdue, _) => date_range("Overdue"),
        (FilterPresetId::DueThisWeek, _) => date_range("This Week"),
        (FilterPresetId::PriorityHigh, "number") => text_filter(column, "equals", "1"),
        (FilterPresetId::PriorityHigh, _) => text_filter(column, "equals", "High"),
        (FilterPresetId::OwnerMe, "tags") => text_filter(column, "tags_contains", "me"),
        (FilterPresetId::OwnerMe, "multi_select") => text_filter(column, "any_of", "me"),
        (FilterPresetId::OwnerMe, _) => text_filter(column, "equals", "me"),
        (FilterPresetId::HasBlockedTasks, "checkbox") => DatabaseFilter {
            value_text: None,
            value_list: Vec::new(),
            ..text_filter(column, "is_true", "")
        },
        (FilterPresetId::HasBlockedTasks, "number") => text_filter(column, "greater_than", "0"),
        (FilterPresetId::HasBlockedTasks, _) => text_filter(column, "contains", "Blocked"),
        (FilterPresetId::ProjectActive, _) => text_filter(column, "equals", "Active"),
    }
}

fn wording(id: FilterPresetId) -> (&'static str, &'static str) {
    match id {
        FilterPresetId::StatusNotDone => ("Status is not Done", "Status"),
        FilterPresetId::DueOverdue => ("Due date is overdue", "Due date"),
        FilterPresetId::DueThisWeek => ("Due date is this week", "Due date"),
        FilterPresetId::PriorityHigh => ("Priority is High", "Priority"),
        FilterPresetId::OwnerMe => ("Owner is \"me\"", "Owner"),
        FilterPresetId::HasBlockedTasks => ("Has blocked tasks", "Blocked tasks"),
        FilterPresetId::ProjectActive => ("Project is active", "Status"),
    }
}

pub fn filter_presets(
    columns: &[DatabaseColumn],
    available: &[DatabasePropertyOption],
) -> Vec<FilterPreset> {
    let properties = Properties { columns, available };
    FilterPresetId::ALL
        .iter()
        .map(|id| {
            let (label, missing_property) = wording(*id);
            FilterPreset {
                id: *id,
                label,
                missing_property,
                target: properties.column_for(*id).map(|column| {
                    let filter = filter_for(*id, &column);
                    (column, filter)
                }),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_use_matching_properties_and_report_missing_ones() {
        let property = |key: &str, kind: &str| DatabasePropertyOption {
            key: key.to_string(),
            kind: kind.to_string(),
            count: 1,
        };
        let columns = [DatabaseColumn::for_property(&property("Stage", "text"))];
        let available = [
            property("due_date", "date"),
            property("prio", "number"),
            property("owner", "checkbox"),
            property("blocked", "checkbox"),
        ];
        let presets = filter_presets(&columns, &available);
        let summary: Vec<_> = presets
            .iter()
            .map(|preset| {
                preset.target.as_ref().map(|(column, filter)| {
                    let value = filter.value_text.as_deref().unwrap_or("-");
                    format!("{} {} {value}", column.id, filter.operator)
                })
            })
            .collect();
        assert_eq!(
            summary.iter().map(Option::as_deref).collect::<Vec<_>>(),
            [
                Some("property:Stage not_equals Done"),
                Some("property:due_date within_last_7_days Overdue"),
                Some("property:due_date within_last_7_days This Week"),
                Some("property:prio equals 1"),
                Some("property:owner equals me"),
                Some("property:blocked is_true -"),
                Some("property:Stage equals Active"),
            ]
        );
        assert!(filter_presets(&[], &[])
            .iter()
            .all(|preset| preset.target.is_none()));
    }
}

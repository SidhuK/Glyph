use std::collections::{BTreeMap, HashSet};

use chrono::{SecondsFormat, Utc};
use uuid::Uuid;

use super::types::{
    DatabaseDefinition, DatabaseSummary, DatabaseViewDefinition, DatabaseViewGrouping,
};

pub const DATABASES_TAB_ID: &str = "__glyph_databases__";

impl DatabaseViewDefinition {
    pub fn from_template(name: &str, template: &Self) -> Self {
        let now = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);
        Self {
            id: Uuid::new_v4().to_string(),
            name: name.to_string(),
            layout: template.layout.clone(),
            search: String::new(),
            icon: None,
            color: None,
            columns: template.columns.clone(),
            sorts: Vec::new(),
            filters: Vec::new(),
            grouping: Some(template.grouping.clone().unwrap_or(DatabaseViewGrouping {
                column_id: "tags".to_string(),
                ascending: true,
            })),
            board_lane_colors: BTreeMap::new(),
            board_lane_order: BTreeMap::new(),
            board_card_order: BTreeMap::new(),
            board_card_fields: Vec::new(),
            created_at: now.clone(),
            updated_at: now,
        }
    }

    pub fn group_by(&mut self, column_id: Option<&str>) {
        let current = self.grouping.take();
        self.grouping = column_id.map(|column_id| {
            current
                .filter(|grouping| grouping.column_id == column_id)
                .unwrap_or_else(|| DatabaseViewGrouping {
                    column_id: column_id.to_string(),
                    ascending: true,
                })
        });
    }
}

impl DatabaseDefinition {
    pub fn view_mut(&mut self, view_id: &str) -> Option<&mut DatabaseViewDefinition> {
        self.views.iter_mut().find(|view| view.id == view_id)
    }

    pub fn changes_summary_of(&self, previous: &Self) -> bool {
        self.name != previous.name
            || self.icon != previous.icon
            || self.color != previous.color
            || self.pinned != previous.pinned
            || self.views.len() != previous.views.len()
            || self.source != previous.source
    }
}

pub fn selected_view_id<'a>(
    views: &'a [DatabaseViewDefinition],
    current: Option<&str>,
    remembered: Option<&str>,
) -> Option<&'a str> {
    let find = |id: &str| views.iter().find(|view| view.id == id);
    current
        .and_then(find)
        .or_else(|| remembered.and_then(find))
        .or_else(|| views.first())
        .map(|view| view.id.as_str())
}

pub fn selected_database_id<'a>(
    summaries: &'a [DatabaseSummary],
    current: Option<&str>,
    requested: Option<&str>,
    remembered: Option<&str>,
) -> Option<&'a str> {
    [current, requested, remembered]
        .into_iter()
        .flatten()
        .find_map(|id| summaries.iter().find(|summary| summary.id == id))
        .or_else(|| summaries.first())
        .map(|summary| summary.id.as_str())
}

pub fn next_collection_name(summaries: &[DatabaseSummary], preferred: Option<&str>) -> String {
    let existing: HashSet<String> = summaries
        .iter()
        .map(|summary| summary.name.trim().to_lowercase())
        .collect();
    let base = preferred
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or("New Collection");
    std::iter::once(base.to_string())
        .chain((2..).map(|suffix| format!("{base} {suffix}")))
        .find(|name| !existing.contains(&name.to_lowercase()))
        .unwrap_or_else(|| base.to_string())
}

pub fn collection_folder_path(path: &str) -> String {
    path.trim().replace('\\', "/").trim_matches('/').to_string()
}

pub fn collection_folder_breadcrumbs(path: &str) -> Vec<(String, String)> {
    let path = collection_folder_path(path);
    let mut parts: Vec<(String, String)> = Vec::new();
    for segment in path.split('/').filter(|segment| !segment.is_empty()) {
        let parent = parts.last().map(|(_, path)| format!("{path}/"));
        let full = format!("{}{segment}", parent.unwrap_or_default());
        parts.push((segment.to_string(), full));
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::databases::types::DatabaseSource;

    fn summary(id: &str, name: &str) -> DatabaseSummary {
        DatabaseSummary {
            id: id.to_string(),
            name: name.to_string(),
            icon: None,
            color: None,
            pinned: false,
            source: DatabaseSource {
                kind: "folder".to_string(),
                value: String::new(),
                recursive: true,
            },
            view_count: 1,
        }
    }

    #[test]
    fn new_collections_get_a_free_name() {
        let summaries = [
            summary("a", "new collection"),
            summary("b", "New Collection 2"),
        ];
        assert_eq!(next_collection_name(&summaries, None), "New Collection 3");
        assert_eq!(next_collection_name(&summaries, Some(" Work ")), "Work");
    }

    #[test]
    fn selection_falls_back_from_current_to_request_to_memory() {
        let summaries = [summary("a", "A"), summary("b", "B"), summary("c", "C")];
        let select =
            |current, requested| selected_database_id(&summaries, current, requested, Some("c"));
        assert_eq!(select(Some("b"), Some("a")), Some("b"));
        assert_eq!(select(Some("gone"), Some("a")), Some("a"));
        assert_eq!(select(None, None), Some("c"));
        assert_eq!(
            selected_database_id(&summaries, None, None, Some("x")),
            Some("a")
        );
        assert_eq!(selected_database_id(&[], None, None, None), None);
    }

    #[test]
    fn breadcrumbs_name_each_folder() {
        let parts = collection_folder_breadcrumbs("/Work\\Plans/");
        let pair = |label: &str, path: &str| (label.to_string(), path.to_string());
        assert_eq!(parts, [pair("Work", "Work"), pair("Plans", "Work/Plans")]);
        assert!(collection_folder_breadcrumbs("").is_empty());
    }
}

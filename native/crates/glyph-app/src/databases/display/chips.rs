use std::collections::BTreeMap;

use glyph_core::{
    api::DatabaseColumn,
    databases::{
        columns::{is_reserved_property_key, normalize_property_key},
        icons::default_column_icon,
    },
    text_order::compare_alphabetic,
};

const TITLE_ONLY: &str = "__glyph_title_only__";
pub const CARD_FIELDS: [&str; 5] = ["date", "task_progress", "status", "priority", "tags"];

#[derive(Clone, Debug, PartialEq)]
pub struct PropertyChip<T> {
    pub value: T,
    pub label: String,
    pub enabled: bool,
    pub pinned: bool,
    pub grouped: bool,
}

fn built_in(column_type: &str, label: &str, width: u32, visible: bool) -> DatabaseColumn {
    let kind = (column_type == "linked_notes").then(|| "relation".to_owned());
    DatabaseColumn {
        id: column_type.to_owned(),
        column_type: column_type.to_owned(),
        label: label.to_owned(),
        icon: Some(default_column_icon(column_type, kind.as_deref()).to_owned()),
        width: Some(width),
        visible,
        property_key: None,
        property_kind: kind,
    }
}

pub fn default_columns() -> Vec<DatabaseColumn> {
    vec![
        built_in("title", "Title", 320, true),
        built_in("tags", "Tags", 220, true),
        built_in("updated", "Updated", 180, true),
    ]
}

fn built_in_columns() -> Vec<DatabaseColumn> {
    let hidden = [
        built_in("folder", "Folder", 220, false),
        built_in("path", "Path", 260, false),
        built_in("linked_notes", "Linked notes", 220, false),
        built_in("created", "Created", 180, false),
    ];
    default_columns().into_iter().chain(hidden).collect()
}

fn choosable_columns(
    configured: &[DatabaseColumn],
    resolved: &[DatabaseColumn],
) -> Vec<(DatabaseColumn, bool)> {
    let known = |id: &str| configured.iter().find(|column| column.id == id);
    let mut entries: Vec<(String, DatabaseColumn, bool)> = Vec::new();
    for column in built_in_columns() {
        let column = known(&column.id).cloned().unwrap_or(column);
        let enabled = column.visible;
        entries.push((column.id.clone(), column, enabled));
    }
    for column in resolved.iter().filter(|column| column.is_property()) {
        let key = normalize_property_key(column.property_key.as_deref().unwrap_or_default());
        let id = format!("property:{key}");
        if key.is_empty()
            || is_reserved_property_key(&key)
            || entries.iter().any(|(taken, ..)| *taken == id)
        {
            continue;
        }
        let enabled = known(&column.id).is_some_and(|column| column.visible);
        entries.push((id, column.clone(), enabled));
    }
    let order: BTreeMap<&str, usize> = configured
        .iter()
        .enumerate()
        .map(|(index, column)| (column.id.as_str(), index))
        .collect();
    let rank = |column: &DatabaseColumn| order.get(column.id.as_str()).copied();
    entries.sort_by(|(_, left, left_on), (_, right, right_on)| {
        right_on
            .cmp(left_on)
            .then_with(|| match (rank(left), rank(right)) {
                (Some(left), Some(right)) => left.cmp(&right),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => compare_alphabetic(&left.label, &right.label),
            })
    });
    entries
        .into_iter()
        .map(|(_, column, enabled)| (column, enabled))
        .collect()
}

fn shown_first<T>(mut chips: Vec<PropertyChip<T>>) -> Vec<PropertyChip<T>> {
    chips.sort_by_key(|chip| !chip.enabled || chip.grouped);
    chips
}

pub fn column_chips(
    configured: &[DatabaseColumn],
    resolved: &[DatabaseColumn],
    group: Option<&DatabaseColumn>,
) -> Vec<PropertyChip<DatabaseColumn>> {
    let chips = choosable_columns(configured, resolved)
        .into_iter()
        .map(|(column, enabled)| {
            let is_title = column.column_type == "title";
            PropertyChip {
                label: column.display_label(),
                enabled,
                pinned: is_title,
                grouped: !is_title && group.is_some_and(|group| group.id == column.id),
                value: column,
            }
        });
    shown_first(chips.collect())
}

pub fn card_fields(fields: &[String]) -> Vec<&'static str> {
    if fields.is_empty() {
        return CARD_FIELDS.into();
    }
    let known = CARD_FIELDS.into_iter();
    known
        .filter(|field| fields.iter().any(|chosen| chosen == field))
        .collect()
}

fn grouped_field(group: Option<&DatabaseColumn>) -> Option<&'static str> {
    let group = group?;
    if group.is_tags() {
        return Some("tags");
    }
    ["status", "priority"]
        .into_iter()
        .find(|kind| group.has_kind(kind))
}

pub fn card_field_chips(
    fields: &[String],
    group: Option<&DatabaseColumn>,
    label: impl Fn(&str) -> String,
) -> Vec<PropertyChip<&'static str>> {
    let (active, grouped) = (card_fields(fields), grouped_field(group));
    let chips = CARD_FIELDS.into_iter().map(|field| PropertyChip {
        value: field,
        label: label(field),
        enabled: active.contains(&field),
        pinned: false,
        grouped: grouped == Some(field),
    });
    shown_first(chips.collect())
}

pub fn toggled_card_fields(fields: &[String], field: &str, enabled: bool) -> Vec<String> {
    let mut chosen: Vec<String> = match fields {
        [] => CARD_FIELDS.map(str::to_owned).into(),
        fields => fields
            .iter()
            .filter(|field| CARD_FIELDS.contains(&field.as_str()))
            .cloned()
            .collect(),
    };
    chosen.retain(|chosen| chosen != field);
    if enabled {
        chosen.push(field.to_owned());
    }
    match chosen.is_empty() {
        true => vec![TITLE_ONLY.to_owned()],
        false => chosen,
    }
}

#[cfg(test)]
mod tests {
    use glyph_core::api::DatabasePropertyOption;

    use super::*;

    fn property(key: &str, kind: &str, visible: bool) -> DatabaseColumn {
        let option = DatabasePropertyOption {
            key: key.to_owned(),
            kind: kind.to_owned(),
            count: 1,
        };
        DatabaseColumn {
            visible,
            ..DatabaseColumn::for_property(&option)
        }
    }

    #[test]
    fn shown_columns_come_first_and_the_group_reads_as_hidden() {
        let status = property("status", "status", true);
        let configured = [
            built_in("title", "Title", 320, true),
            property("due", "date", false),
            status.clone(),
        ];
        let mut resolved = configured.to_vec();
        resolved.push(property("area", "text", false));
        let chips = column_chips(&configured, &resolved, Some(&status));
        let labels: Vec<_> = chips.iter().map(|chip| chip.label.as_str()).collect();
        assert_eq!(labels[..4], ["Title", "Tags", "Updated", "Status"]);
        assert_eq!(labels[4], "Due");
        assert!(chips[0].pinned && chips[3].grouped);
        assert!(labels.contains(&"Area") && labels.contains(&"Linked notes"));
    }

    #[test]
    fn hiding_every_card_field_keeps_the_title_only() {
        assert_eq!(toggled_card_fields(&[], "date", false).len(), 4);
        let only = ["tags".to_owned()];
        let none = toggled_card_fields(&only, "tags", false);
        assert_eq!(none, [TITLE_ONLY]);
        assert!(card_fields(&none).is_empty());
        assert_eq!(toggled_card_fields(&none, "date", true), ["date"]);
    }
}

use std::collections::HashSet;

use super::icons::default_column_icon;
use super::types::{DatabaseCellValue, DatabaseColumn, DatabasePropertyOption, DatabaseRow};

const RESERVED_PROPERTY_KEYS: [&str; 7] = [
    "created",
    "folder",
    "glyph",
    "linked_notes",
    "path",
    "tags",
    "updated",
];

pub const STATUS_COLUMN_WIDTH: u32 = 30;

pub fn normalize_property_key(key: &str) -> String {
    key.trim().to_lowercase()
}

pub fn is_reserved_property_key(key: &str) -> bool {
    RESERVED_PROPERTY_KEYS.contains(&normalize_property_key(key).as_str())
}

impl DatabaseCellValue {
    pub fn text(kind: &str, value: impl Into<String>) -> Self {
        Self {
            kind: kind.to_string(),
            value_text: Some(value.into()),
            value_bool: None,
            value_list: Vec::new(),
        }
    }

    pub fn list(kind: &str, value_list: Vec<String>) -> Self {
        Self {
            kind: kind.to_string(),
            value_text: None,
            value_bool: None,
            value_list,
        }
    }

    pub fn checkbox(value_bool: Option<bool>) -> Self {
        Self {
            kind: "checkbox".to_string(),
            value_text: None,
            value_bool,
            value_list: Vec::new(),
        }
    }
}

impl DatabaseColumn {
    pub fn for_property(property: &DatabasePropertyOption) -> Self {
        let key = property.key.trim();
        Self {
            id: format!("property:{key}"),
            column_type: "property".to_string(),
            label: key.to_string(),
            icon: Some(default_column_icon("property", Some(&property.kind)).to_string()),
            width: None,
            visible: true,
            property_key: Some(key.to_string()),
            property_kind: Some(property.kind.clone()),
        }
    }

    pub fn hidden_for_property(property: &DatabasePropertyOption) -> Self {
        Self {
            visible: false,
            ..Self::for_property(property)
        }
    }

    pub fn has_kind(&self, kind: &str) -> bool {
        self.property_kind.as_deref() == Some(kind)
    }

    pub fn is_property(&self) -> bool {
        self.column_type == "property"
    }

    pub fn is_tags(&self) -> bool {
        self.column_type == "tags" || self.has_kind("tags")
    }

    pub fn is_date(&self) -> bool {
        matches!(self.column_type.as_str(), "created" | "updated")
            || self.has_kind("date")
            || self.has_kind("datetime")
    }

    pub fn is_status(&self) -> bool {
        self.is_property() && self.has_kind("status")
    }

    pub fn is_editable(&self) -> bool {
        !matches!(
            self.column_type.as_str(),
            "path" | "folder" | "created" | "updated"
        )
    }

    pub fn display_label(&self) -> String {
        self.label
            .split(|letter: char| letter.is_whitespace() || matches!(letter, '_' | '-'))
            .filter(|word| !word.is_empty())
            .enumerate()
            .map(|(index, word)| {
                if index == 0 {
                    capitalized(word)
                } else if is_plain_capitalized(word) {
                    word.to_lowercase()
                } else {
                    word.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn width_limits(&self) -> (u32, u32) {
        if self.column_type == "title" {
            (240, 560)
        } else if self.is_status() {
            (STATUS_COLUMN_WIDTH, STATUS_COLUMN_WIDTH)
        } else {
            (64, 360)
        }
    }

    pub fn width_or_default(&self) -> u32 {
        self.width.unwrap_or_else(|| {
            if self.column_type == "title" {
                240
            } else if self.is_status() {
                STATUS_COLUMN_WIDTH
            } else if self.is_tags() {
                200
            } else if self.is_date() {
                104
            } else if self.has_kind("priority") {
                112
            } else if self.has_kind("checkbox") {
                72
            } else {
                152
            }
        })
    }

    pub(super) fn typed_value(&self, value: &DatabaseCellValue) -> DatabaseCellValue {
        if value.kind != "text" {
            return value.clone();
        }
        match self.property_kind.as_deref() {
            Some(kind @ ("multi_select" | "relation")) => {
                let text = value.value_text.iter();
                let list = match value.value_list.is_empty() {
                    true => text
                        .filter(|text| !text.trim().is_empty())
                        .cloned()
                        .collect(),
                    false => value.value_list.clone(),
                };
                DatabaseCellValue::list(kind, list)
            }
            _ => DatabaseCellValue {
                value_list: Vec::new(),
                ..value.clone()
            },
        }
    }

    pub fn cell_value(&self, row: &DatabaseRow) -> DatabaseCellValue {
        match self.column_type.as_str() {
            "title" => DatabaseCellValue::text("text", &row.title),
            "tags" => DatabaseCellValue::list("tags", row.tags.clone()),
            "path" => DatabaseCellValue::text("text", &row.note_path),
            "folder" if row.folder.is_empty() => DatabaseCellValue::text("text", "/"),
            "folder" => DatabaseCellValue::text("text", &row.folder),
            "created" => DatabaseCellValue::text("datetime", &row.created),
            "updated" => DatabaseCellValue::text("datetime", &row.updated),
            "linked_notes" => DatabaseCellValue::list("relation", row.linked_notes.clone()),
            _ => self
                .property_key
                .as_ref()
                .and_then(|key| row.properties.get(key))
                .map(|value| self.typed_value(value))
                .unwrap_or_else(|| {
                    DatabaseCellValue::list(
                        self.property_kind.as_deref().unwrap_or("text"),
                        Vec::new(),
                    )
                }),
        }
    }
}

fn capitalized(word: &str) -> String {
    let mut letters = word.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

fn is_plain_capitalized(word: &str) -> bool {
    let mut letters = word.chars();
    letters.next().is_some_and(char::is_uppercase)
        && word.chars().count() > 1
        && letters.all(char::is_lowercase)
}

pub fn columns_with_available_properties(
    columns: &[DatabaseColumn],
    available: &[DatabasePropertyOption],
) -> Vec<DatabaseColumn> {
    let mut resolved = columns.to_vec();
    let mut ids: HashSet<String> = columns.iter().map(|column| column.id.clone()).collect();
    let mut keys: HashSet<String> = columns
        .iter()
        .filter(|column| column.is_property())
        .filter_map(|column| column.property_key.as_deref())
        .map(normalize_property_key)
        .collect();
    for property in available {
        let key = normalize_property_key(&property.key);
        if key.is_empty()
            || is_reserved_property_key(&key)
            || keys.contains(&key)
            || ids.contains(&format!("property:{key}"))
        {
            continue;
        }
        let column = DatabaseColumn::hidden_for_property(property);
        if ids.insert(column.id.clone()) {
            keys.insert(key);
            resolved.push(column);
        }
    }
    resolved
}

pub fn ensure_column(columns: &mut Vec<DatabaseColumn>, column: DatabaseColumn) {
    if !columns.iter().any(|entry| entry.id == column.id) {
        columns.push(column);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_use_sentence_case_and_keep_names() {
        let label = |text: &str| {
            let property = DatabasePropertyOption {
                key: text.to_string(),
                kind: "text".to_string(),
                count: 1,
            };
            DatabaseColumn::for_property(&property).display_label()
        };
        assert_eq!(label("completed_on"), "Completed on");
        assert_eq!(label("Linked Notes"), "Linked notes");
        assert_eq!(label("source GitHub URL"), "Source GitHub URL");
    }

    #[test]
    fn known_and_reserved_properties_are_not_added_twice() {
        let property = |key: &str| DatabasePropertyOption {
            key: key.to_string(),
            kind: "text".to_string(),
            count: 1,
        };
        let columns = [DatabaseColumn::for_property(&property("Status"))];
        let available = ["status", "Tags", " ", "Owner", "owner"].map(property);
        let ids: Vec<String> = columns_with_available_properties(&columns, &available)
            .into_iter()
            .map(|column| column.id)
            .collect();
        assert_eq!(ids, ["property:Status", "property:Owner"]);
    }
}

use chrono::NaiveDate;
use serde_yaml::Value;

use crate::notes::properties::{is_priority_key, is_status_key};

fn property_summary(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Bool(v) => v.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        Value::Sequence(items) => items
            .iter()
            .map(property_summary)
            .filter(|item| !item.trim().is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        other => serde_yaml::to_string(other)
            .unwrap_or_default()
            .trim()
            .to_string(),
    }
}

fn priority_summary(value: &Value) -> String {
    match value {
        Value::Bool(false) => "no".to_string(),
        _ => property_summary(value),
    }
}

fn property_kind(key: &str, value: &Value) -> &'static str {
    if is_status_key(key) {
        return "status";
    }
    if is_priority_key(key) {
        return "priority";
    }

    match value {
        Value::Bool(_) => "checkbox",
        Value::Sequence(_) if key.eq_ignore_ascii_case("tags") => "tags",
        Value::String(text) => infer_string_kind(text),
        _ => "text",
    }
}

fn infer_string_kind(value: &str) -> &'static str {
    let trimmed = value.trim();
    if trimmed != value {
        return "text";
    }
    if NaiveDate::parse_from_str(trimmed, "%Y-%m-%d")
        .ok()
        .is_some_and(|parsed| parsed.format("%F").to_string() == trimmed)
    {
        return "date";
    }
    "text"
}

pub struct ParsedProperty {
    pub key: String,
    pub value_type: &'static str,
    pub value_text: String,
    pub value_json: String,
    pub ordinal: i64,
}

pub fn parse_properties_from_mapping(
    mapping: &serde_yaml::Mapping,
) -> Result<Vec<ParsedProperty>, String> {
    let mut out = Vec::with_capacity(mapping.len());
    for (ordinal, (key, value)) in mapping.iter().enumerate() {
        let Some(key) = key.as_str() else {
            continue;
        };
        let value_type = property_kind(key, value);
        let value_text = if value_type == "priority" {
            priority_summary(value)
        } else {
            property_summary(value)
        };
        let Ok(value_json) = serde_json::to_string(value) else {
            continue;
        };
        out.push(ParsedProperty {
            key: key.to_string(),
            value_type,
            value_text,
            value_json,
            ordinal: ordinal as i64,
        });
    }
    Ok(out)
}

pub fn insert_parsed_properties(
    tx: &rusqlite::Transaction<'_>,
    note_id: &str,
    properties: &[ParsedProperty],
) -> Result<(), String> {
    if properties.is_empty() {
        return Ok(());
    }
    let mut stmt = tx
        .prepare_cached(
            "INSERT OR REPLACE INTO note_properties(note_id, key, value_type, value_text, value_json, ordinal) VALUES(?, ?, ?, ?, ?, ?)",
        )
        .map_err(|e| e.to_string())?;
    for prop in properties {
        stmt.execute(rusqlite::params![
            note_id,
            prop.key,
            prop.value_type,
            prop.value_text,
            prop.value_json,
            prop.ordinal
        ])
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn delete_note_properties(tx: &rusqlite::Transaction<'_>, note_id: &str) -> Result<(), String> {
    let mut stmt = tx
        .prepare_cached("DELETE FROM note_properties WHERE note_id = ?")
        .map_err(|e| e.to_string())?;
    stmt.execute([note_id]).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_yaml::Value;

    use super::property_kind;

    #[test]
    fn keeps_frontmatter_property_kinds_minimal() {
        assert_eq!(
            property_kind("published", &Value::String("2026-03-12".to_string())),
            "date"
        );
        assert_eq!(
            property_kind(
                "starts_at",
                &Value::String("2026-03-12T09:30:00+05:30".to_string()),
            ),
            "text"
        );
        assert_eq!(
            property_kind("status", &Value::String("In Progress".to_string())),
            "status"
        );
        assert_eq!(
            property_kind("stage", &Value::String("blocked".to_string())),
            "text"
        );
        assert_eq!(
            property_kind("status", &Value::String("someday".to_string())),
            "status"
        );
        assert_eq!(
            property_kind("review status", &Value::String("idea".to_string())),
            "status"
        );
        assert_eq!(
            property_kind("priority", &Value::String("High".to_string())),
            "priority"
        );
        assert_eq!(
            property_kind("Review Priority", &Value::String("High".to_string())),
            "priority"
        );
        assert_eq!(
            property_kind("prioritization", &Value::String("High".to_string())),
            "text"
        );
        assert_eq!(property_kind("count", &Value::Number(3.into())), "text");
    }
}

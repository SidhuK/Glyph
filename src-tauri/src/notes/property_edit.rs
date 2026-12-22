use serde::{Deserialize, Serialize};
use serde_yaml::{Mapping, Value};

use super::frontmatter::{parse_frontmatter_mapping, rename_yaml_key, set_yaml_key};
use super::properties::{is_nested, scalar_text};
use super::types::NoteProperty;

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PropertyEdit {
    Add { property: NoteProperty },
    Set { property: NoteProperty },
    Remove { key: String },
    Rename { from: String, to: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PropertyEditError {
    EmptyName,
    DuplicateName,
    MissingProperty,
    UnsafeLayout,
}

fn parsed_number(text: &str) -> Option<Value> {
    serde_yaml::from_str::<Value>(text)
        .ok()
        .filter(Value::is_number)
}

fn text_value(text: &str, current: Option<&Value>) -> Value {
    match current {
        Some(Value::Null) if text.is_empty() => Value::Null,
        Some(Value::Number(_)) => {
            parsed_number(text).unwrap_or_else(|| Value::String(text.to_string()))
        }
        _ => Value::String(text.to_string()),
    }
}

fn list_value(items: &[String], current: Option<&Value>) -> Value {
    let mut unused = current
        .and_then(Value::as_sequence)
        .cloned()
        .unwrap_or_default();
    let numeric = !unused.is_empty() && unused.iter().all(Value::is_number);
    let values = items.iter().map(|text| {
        let existing = unused
            .iter()
            .position(|item| scalar_text(item).as_ref() == Some(text));
        match existing {
            Some(index) => unused.remove(index),
            None => parsed_number(text)
                .filter(|_| numeric)
                .unwrap_or_else(|| Value::String(text.clone())),
        }
    });
    Value::Sequence(values.collect())
}

fn property_value(property: &NoteProperty, current: Option<&Value>) -> Value {
    match property.kind.as_str() {
        "checkbox" => Value::Bool(property.value_bool.unwrap_or(false)),
        "tags" | "list" => list_value(&property.value_list, current),
        _ => text_value(property.value_text.as_deref().unwrap_or_default(), current),
    }
}

fn available_name<'a>(
    mapping: &Mapping,
    name: &'a str,
    renamed_from: Option<&str>,
) -> Result<&'a str, PropertyEditError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(PropertyEditError::EmptyName);
    }
    let taken = mapping
        .keys()
        .filter_map(Value::as_str)
        .filter(|key| Some(*key) != renamed_from)
        .any(|key| key.to_lowercase() == name.to_lowercase());
    if taken {
        return Err(PropertyEditError::DuplicateName);
    }
    Ok(name)
}

fn edit_yaml(yaml: &str, edit: &PropertyEdit, newline: &str) -> Result<String, PropertyEditError> {
    let mapping =
        parse_frontmatter_mapping(Some(yaml)).map_err(|_| PropertyEditError::UnsafeLayout)?;
    let current = |key: &str| mapping.get(key).ok_or(PropertyEditError::MissingProperty);
    let edited = match edit {
        PropertyEdit::Add { property } => {
            let name = available_name(&mapping, &property.key, None)?;
            set_yaml_key(yaml, name, Some(&property_value(property, None)), newline)
        }
        PropertyEdit::Set { property } => {
            let current = current(&property.key)?;
            if is_nested(current) {
                return Err(PropertyEditError::UnsafeLayout);
            }
            let value = property_value(property, Some(current));
            set_yaml_key(yaml, &property.key, Some(&value), newline)
        }
        PropertyEdit::Remove { key } => {
            current(key)?;
            set_yaml_key(yaml, key, None, newline)
        }
        PropertyEdit::Rename { from, to } => {
            current(from)?;
            let name = available_name(&mapping, to, Some(from))?;
            if name == from {
                return Ok(yaml.to_string());
            }
            rename_yaml_key(yaml, from, name)
        }
    };
    edited.map_err(|_| PropertyEditError::UnsafeLayout)
}

fn delimited_yaml<'a>(text: &'a str, newline: &str) -> Result<&'a str, PropertyEditError> {
    if !text.starts_with("---") {
        return Ok(text);
    }
    let after_opening = text
        .strip_prefix("---")
        .and_then(|rest| rest.strip_prefix(newline));
    if after_opening == Some("---") {
        return Ok("");
    }
    after_opening
        .and_then(|rest| rest.strip_suffix("---"))
        .and_then(|rest| rest.strip_suffix(newline))
        .ok_or(PropertyEditError::UnsafeLayout)
}

#[tauri::command]
pub fn note_frontmatter_edit_property(
    frontmatter: Option<String>,
    edit: PropertyEdit,
) -> Result<Option<String>, PropertyEditError> {
    let text = frontmatter.as_deref().unwrap_or_default().trim();
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let next = edit_yaml(delimited_yaml(text, newline)?, &edit, newline)?;
    if next.trim().is_empty() {
        return Ok(None);
    }
    Ok(Some(format!("---{newline}{next}{newline}---{newline}")))
}

#[cfg(test)]
mod tests {
    use super::{note_frontmatter_edit_property, NoteProperty, PropertyEdit, PropertyEditError};

    const NOTE: &str = "---\n# keep me\ntitle: Old # why\naliases: [a, 'b, c']\nrating: 5\nempty:\nyears:\n  - 2024\nmeta:\n  a: 1\n---\n";

    fn property(key: &str, kind: &str, text: &str, list: &[&str]) -> NoteProperty {
        NoteProperty {
            key: key.into(),
            kind: kind.into(),
            value_text: Some(text.into()),
            value_bool: None,
            value_list: list.iter().map(|item| item.to_string()).collect(),
        }
    }

    fn edit(note: &str, edit: PropertyEdit) -> Result<Option<String>, PropertyEditError> {
        note_frontmatter_edit_property(Some(note.into()), edit)
    }

    fn set(property: NoteProperty) -> PropertyEdit {
        PropertyEdit::Set { property }
    }

    fn rename(from: &str, to: &str) -> PropertyEdit {
        PropertyEdit::Rename {
            from: from.into(),
            to: to.into(),
        }
    }

    fn remove(key: &str) -> PropertyEdit {
        PropertyEdit::Remove { key: key.into() }
    }

    #[test]
    fn changes_only_the_edited_property() {
        let cases = [
            (
                set(property("title", "text", "New", &[])),
                "title: Old",
                "title: New",
            ),
            (
                set(property("rating", "text", "6", &[])),
                "rating: 5",
                "rating: 6",
            ),
            (
                set(property("aliases", "list", "", &["a", "b, c", "d"])),
                "[a, 'b, c']",
                "[a, \"b, c\", d]",
            ),
            (
                set(property("years", "list", "", &["2024", "2025"])),
                "  - 2024\n",
                "  - 2024\n  - 2025\n",
            ),
            (rename("rating", "score"), "rating: 5", "score: 5"),
            (rename("rating", "Rating"), "rating: 5", "Rating: 5"),
            (remove("rating"), "rating: 5\n", ""),
            (
                PropertyEdit::Add {
                    property: property(" owner ", "text", "me", &[]),
                },
                "  a: 1\n",
                "  a: 1\nowner: me\n",
            ),
        ];
        for (change, before, after) in cases {
            assert_eq!(edit(NOTE, change), Ok(Some(NOTE.replace(before, after))));
        }
    }

    #[test]
    fn leaves_the_note_unchanged_when_the_value_is_the_same() {
        for same in [
            property("rating", "url", "5", &[]),
            property("empty", "text", "", &[]),
            property("years", "list", "", &["2024"]),
        ] {
            assert_eq!(edit(NOTE, set(same)), Ok(Some(NOTE.into())));
        }
    }

    #[test]
    fn refuses_edits_that_would_lose_data() {
        let cases = [
            (rename("title", "RATING"), PropertyEditError::DuplicateName),
            (rename("title", " "), PropertyEditError::EmptyName),
            (remove("missing"), PropertyEditError::MissingProperty),
            (
                set(property("meta", "text", "a: 2", &[])),
                PropertyEditError::UnsafeLayout,
            ),
        ];
        for (change, error) in cases {
            assert_eq!(edit(NOTE, change), Err(error));
        }
        for note in ["---\ntitle: Old", "---\n{title: Old, b: 1}\n---\n"] {
            assert_eq!(
                edit(note, set(property("title", "text", "New", &[]))),
                Err(PropertyEditError::UnsafeLayout)
            );
        }
    }

    #[test]
    fn edits_notes_whose_names_differ_only_by_case() {
        let note = "---\nStatus: a\nstatus: b\n---\n";
        assert_eq!(
            edit(note, set(property("status", "status", "c", &[]))),
            Ok(Some(note.replace("status: b", "status: c")))
        );
    }

    #[test]
    fn creates_and_removes_the_frontmatter_block() {
        let add = || PropertyEdit::Add {
            property: property("title", "text", "New", &[]),
        };
        let created = Some("---\ntitle: New\n---\n".to_string());
        assert_eq!(
            note_frontmatter_edit_property(None, add()),
            Ok(created.clone())
        );
        assert_eq!(edit("---\n---\n", add()), Ok(created));
        assert_eq!(edit("---\ntitle: a\n---", remove("title")), Ok(None));
    }
}

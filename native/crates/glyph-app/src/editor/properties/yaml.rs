use glyph_core::{
    api::{NoteProperty, note_frontmatter_parse_properties},
    notes::frontmatter::{edit::set_frontmatter_key, parse_frontmatter_mapping, split_frontmatter},
};
use serde_yaml::{Mapping, Value};

pub fn read_properties(block: &str) -> Result<Vec<NoteProperty>, String> {
    note_frontmatter_parse_properties(Some(block.to_owned()))
}

fn mapping_of(block: &str) -> Result<Mapping, String> {
    parse_frontmatter_mapping(split_frontmatter(block).0)
}

fn numeric(text: &str) -> Option<Value> {
    match serde_yaml::from_str(text).ok()? {
        value @ Value::Number(_) => Some(value),
        _ => None,
    }
}

fn is_plain_list(value: &Value) -> bool {
    value.as_sequence().is_some_and(|items| {
        let scalar = |item: &Value| item.is_string() || item.is_number() || item.is_bool();
        items.iter().all(scalar)
    })
}

fn list(items: impl IntoIterator<Item = String>) -> Value {
    Value::Sequence(items.into_iter().map(Value::String).collect())
}

fn value_for(property: &NoteProperty, held: Option<&Value>) -> Value {
    let text = property.value_text.clone().unwrap_or_default();
    match property.kind.as_str() {
        "checkbox" => Value::Bool(property.value_bool.unwrap_or(false)),
        "tags" => list(property.value_list.iter().cloned()),
        "text" if held.is_some_and(is_plain_list) => {
            let items = text.split(',').map(|item| item.trim().to_owned());
            list(items.filter(|item| !item.is_empty()))
        }
        "text" if held.is_some_and(Value::is_number) => {
            numeric(&text).unwrap_or(Value::String(text))
        }
        _ => Value::String(text),
    }
}

pub fn write_property(block: &str, property: &NoteProperty) -> Result<String, String> {
    let mapping = mapping_of(block)?;
    let value = value_for(property, mapping.get(property.key.as_str()));
    set_frontmatter_key(block, &property.key, Some(&value))
}

pub fn remove_property(block: &str, key: &str) -> Result<String, String> {
    let left = set_frontmatter_key(block, key, None)?;
    let yaml = split_frontmatter(&left).0.unwrap_or_default();
    Ok(match yaml.trim() {
        "" => String::new(),
        _ => left,
    })
}

fn key_text(key: &str) -> Result<String, String> {
    let written = serde_yaml::to_string(key).map_err(|error| error.to_string())?;
    let written = written.trim_end();
    match written.contains('\n') {
        true => serde_json::to_string(key).map_err(|error| error.to_string()),
        false => Ok(written.to_owned()),
    }
}

pub fn rename_property(block: &str, from: &str, to: &str) -> Result<String, String> {
    let mapping = mapping_of(block)?;
    let taken = |key: &Value| {
        let key = key.as_str().unwrap_or_default();
        key != from && key.eq_ignore_ascii_case(to)
    };
    if mapping.keys().any(taken) {
        return Err(format!("duplicate property key '{to}'"));
    }
    let renamed = |(key, value): (&Value, &Value)| {
        let key = match key.as_str() == Some(from) {
            true => Value::String(to.to_owned()),
            false => key.clone(),
        };
        (key, value.clone())
    };
    let expected: Mapping = mapping.iter().map(renamed).collect();
    let written = key_text(to)?;
    let mut at = 0;
    for line in block.split_inclusive('\n') {
        let start = at;
        at += line.len();
        for (colon, _) in line.match_indices(':') {
            let name = line[..colon].trim_end();
            let parsed = serde_yaml::from_str::<Value>(name).ok();
            if parsed.as_ref().and_then(Value::as_str) != Some(from) || name.starts_with(' ') {
                continue;
            }
            let mut candidate = block.to_owned();
            candidate.replace_range(start..start + name.len(), &written);
            if mapping_of(&candidate).as_ref() == Ok(&expected) {
                return Ok(candidate);
            }
        }
    }
    Err(format!(
        "Cannot safely rename the '{from}' property in this frontmatter"
    ))
}

pub fn write_block(text: &str, newline: &str) -> String {
    let text = text.trim_matches(['\r', '\n']);
    if text.trim().is_empty() {
        return String::new();
    }
    let fenced = format!("{text}\n");
    let inner = split_frontmatter(&fenced).0.unwrap_or(text);
    let lines: Vec<&str> = inner.lines().collect();
    let inner = lines.join(newline);
    format!("---{newline}{inner}{newline}---{newline}")
}

pub fn newline_of(block: &str) -> &'static str {
    match block.starts_with("---\r\n") {
        true => "\r\n",
        false => "\n",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCK: &str = "---\r\n# about\r\ntitle: \"Plan\"   # keep\r\ncount: 5\r\naliases: [One, Two]\r\nnested:\r\n  deep: {a: 1}\r\ntags:\r\n    - a\r\n    - b\r\n---\r\n";

    fn property(key: &str) -> NoteProperty {
        let mut all = read_properties(BLOCK).unwrap().into_iter();
        all.find(|property| property.key == key).unwrap()
    }

    #[test]
    fn an_edit_touches_only_its_own_property() {
        let edits = [
            ("title", "Next", "\"Plan\"", "Next"),
            ("count", "6", "count: 5", "count: 6"),
            ("aliases", "One, Three", "[One, Two]", "[One, Three]"),
        ];
        for (key, text, old, new) in edits {
            let mut changed = property(key);
            changed.value_text = Some(text.to_owned());
            let written = write_property(BLOCK, &changed).unwrap();
            let expected = match key {
                "title" => BLOCK.replace("\"Plan\"   #", "Next #"),
                _ => BLOCK.replace(old, new),
            };
            assert_eq!(written, expected);
        }
        let mut tags = property("tags");
        tags.value_list.push("c".to_owned());
        let written = write_property(BLOCK, &tags).unwrap();
        assert_eq!(written, BLOCK.replace("- b\r\n", "- b\r\n    - c\r\n"));
    }

    #[test]
    fn a_property_is_renamed_where_it_stands() {
        let renamed = rename_property(BLOCK, "count", "total").unwrap();
        assert_eq!(renamed, BLOCK.replace("count:", "total:"));
        assert!(rename_property(BLOCK, "count", "Title").is_err());
        assert!(rename_property(BLOCK, "deep", "other").is_err());
    }

    #[test]
    fn the_last_property_takes_the_block_with_it() {
        let block = "---\nstatus: todo\n---\n";
        assert_eq!(remove_property(block, "status").unwrap(), "");
        let written = write_property("", &read_properties(block).unwrap()[0]).unwrap();
        assert_eq!(written, block);
    }

    #[test]
    fn raw_text_is_fenced_once() {
        assert_eq!(write_block("a: 1", "\n"), "---\na: 1\n---\n");
        let fenced = "---\r\na: 1\r\nb: 2\r\n---";
        assert_eq!(write_block(fenced, "\r\n"), format!("{fenced}\r\n"));
        assert_eq!(write_block("  \n", "\n"), "");
    }
}

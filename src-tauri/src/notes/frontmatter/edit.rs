use serde_yaml::{Mapping, Value};

use super::{parse_frontmatter_mapping, split_frontmatter};

fn line_ending(text: &str) -> &'static str {
    match text.split_once('\n') {
        Some((line, _)) if line.ends_with('\r') => "\r\n",
        _ => "\n",
    }
}

struct KeyBlock {
    start: usize,
    end: usize,
    /// The key as written in the file, including any quotes.
    key_text: String,
    comment: Option<String>,
    /// Standalone comment lines between the block's members.
    comment_lines: Vec<String>,
    /// Indent before `- ` when the value is a block sequence.
    item_indent: Option<String>,
}

/// Splits a top-level `key: value` line when its key is `target`.
fn split_key<'a>(content: &'a str, target: &Value) -> Option<(&'a str, &'a str)> {
    if content.starts_with(char::is_whitespace) {
        return None;
    }
    content.match_indices(':').find_map(|(index, _)| {
        let parsed = parse_frontmatter_mapping(Some(&content[..=index])).ok()?;
        (parsed.len() == 1 && parsed.contains_key(target))
            .then(|| (&content[..index], &content[index + 1..]))
    })
}

/// The `# comment` ending a line, found where cutting it leaves the parsed line unchanged.
fn trailing_comment(content: &str) -> Option<String> {
    let full = parse_frontmatter_mapping(Some(content)).ok()?;
    content.match_indices('#').find_map(|(index, _)| {
        let value = content[..index].strip_suffix([' ', '\t'])?;
        (parse_frontmatter_mapping(Some(value)).ok()? == full).then(|| content[index..].to_string())
    })
}

/// A `#` line is a comment, not scalar text, only if deleting it leaves the parsed YAML unchanged.
fn is_comment_line(yaml: &str, start: usize, line: &str, mapping: &Mapping) -> bool {
    let without = format!("{}{}", &yaml[..start], &yaml[start + line.len()..]);
    parse_frontmatter_mapping(Some(&without)).ok().as_ref() == Some(mapping)
}

/// The top-level `key:` line plus its indented or `- ` continuation lines.
fn find_block(yaml: &str, mapping: &Mapping, target: &Value) -> Option<KeyBlock> {
    let mut offset = 0;
    let mut block: Option<KeyBlock> = None;
    let mut inline_value = false;
    let mut pending_comments = Vec::new();
    for line in yaml.split_inclusive('\n') {
        let content = line.trim_end_matches(['\r', '\n']);
        let trimmed = content.trim_start();
        match &mut block {
            None => {
                if let Some((key_text, rest)) = split_key(content, target) {
                    let value = rest.trim();
                    inline_value = !value.is_empty() && !value.starts_with('#');
                    block = Some(KeyBlock {
                        start: offset,
                        end: offset + line.len(),
                        key_text: key_text.to_string(),
                        comment: trailing_comment(content),
                        comment_lines: Vec::new(),
                        item_indent: None,
                    });
                }
            }
            Some(found) => {
                if trimmed.is_empty() {
                    // Blank lines only belong to the block when more members follow.
                } else if trimmed.starts_with('#') && is_comment_line(yaml, offset, line, mapping) {
                    // Comments after the last member stay outside the block.
                    pending_comments.push(content);
                } else if content.starts_with(char::is_whitespace)
                    || content == "-"
                    || content.starts_with("- ")
                {
                    found.end = offset + line.len();
                    found
                        .comment_lines
                        .extend(pending_comments.drain(..).map(str::to_string));
                    if !inline_value
                        && found.item_indent.is_none()
                        && (trimmed == "-" || trimmed.starts_with("- "))
                    {
                        found.item_indent = Some(content[..content.len() - trimmed.len()].into());
                    }
                } else {
                    break;
                }
            }
        }
        offset += line.len();
    }
    block
}

fn render_item(value: &Value, flow: bool) -> Result<String, String> {
    let rendered = serde_yaml::to_string(value).map_err(|e| e.to_string())?;
    let rendered = rendered.trim_end_matches('\n');
    if rendered.contains('\n') {
        return Err("list items must fit on one line".to_string());
    }
    if flow && !rendered.starts_with(['\'', '"']) && rendered.contains([',', '[', ']', '{', '}']) {
        return serde_json::to_string(value).map_err(|e| e.to_string());
    }
    Ok(rendered.to_string())
}

fn render_entry(
    key_text: &str,
    value: &Value,
    item_indent: Option<&str>,
    comment: Option<&str>,
    newline: &str,
) -> Result<String, String> {
    let comment = comment
        .map(|comment| format!(" {comment}"))
        .unwrap_or_default();
    match (value, item_indent) {
        (Value::Sequence(items), _) if items.is_empty() => Ok(format!("{key_text}: []{comment}")),
        (Value::Sequence(items), Some(indent)) => {
            let mut out = format!("{key_text}:{comment}");
            for item in items {
                out.push_str(&format!("{newline}{indent}- {}", render_item(item, false)?));
            }
            Ok(out)
        }
        (Value::Sequence(items), None) => {
            let rendered = items
                .iter()
                .map(|item| render_item(item, true))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(format!("{key_text}: [{}]{comment}", rendered.join(", ")))
        }
        _ => {
            let rendered = serde_yaml::to_string(value).map_err(|e| e.to_string())?;
            let rendered = rendered.trim_end_matches('\n');
            Ok(match rendered.split_once('\n') {
                None => format!("{key_text}: {rendered}{comment}"),
                Some((first, rest)) => {
                    format!(
                        "{key_text}: {first}{comment}{newline}{}",
                        rest.replace('\n', newline)
                    )
                }
            })
        }
    }
}

/// Sets (`Some`) or removes (`None`) one top-level key in raw frontmatter YAML.
/// Every other byte stays as written; layouts that cannot be edited safely are rejected.
pub fn set_yaml_key(
    yaml: &str,
    key: &str,
    value: Option<&Value>,
    newline: &str,
) -> Result<String, String> {
    let mapping = parse_frontmatter_mapping(Some(yaml))?;
    let target = Value::String(key.to_string());
    let mut expected = mapping.clone();
    match value {
        Some(value) => {
            expected.insert(target.clone(), value.clone());
        }
        None => {
            expected.remove(&target);
        }
    }
    if expected == mapping {
        return Ok(yaml.to_string());
    }
    let unsafe_edit = || format!("Cannot safely edit the '{key}' property in this frontmatter");
    let candidates = match find_block(yaml, &mapping, &target) {
        Some(block) => {
            let ends_with_newline = yaml[..block.end].ends_with('\n');
            let mut candidate = yaml[..block.start].to_string();
            let replacement = match value {
                Some(value) => {
                    let entry = render_entry(
                        &block.key_text,
                        value,
                        block.item_indent.as_deref(),
                        block.comment.as_deref(),
                        newline,
                    )?;
                    let comments = block.comment_lines.iter().map(String::as_str);
                    // Outside a block list, indented comments could land inside a `|` scalar.
                    let lines: Vec<_> = match (value, entry.split_once(newline)) {
                        (Value::Sequence(_), Some((first, rest))) => std::iter::once(first)
                            .chain(comments)
                            .chain([rest])
                            .collect(),
                        _ => std::iter::once(entry.as_str())
                            .chain(comments.map(str::trim_start))
                            .collect(),
                    };
                    Some(lines.join(newline))
                }
                None => {
                    let kept: Vec<_> = block
                        .comment
                        .into_iter()
                        .chain(block.comment_lines)
                        .collect();
                    (!kept.is_empty()).then(|| kept.join(newline))
                }
            };
            match replacement {
                Some(text) => {
                    candidate.push_str(&text);
                    if ends_with_newline {
                        candidate.push_str(newline);
                    }
                }
                None if !ends_with_newline => {
                    // The removed block was the last line; drop the line break before it.
                    if candidate.ends_with('\n') {
                        candidate.pop();
                    }
                    if candidate.ends_with('\r') {
                        candidate.pop();
                    }
                }
                None => {}
            }
            candidate.push_str(&yaml[block.end..]);
            vec![candidate]
        }
        None if mapping.contains_key(&target) => return Err(unsafe_edit()),
        None => {
            let Some(value) = value else {
                return Ok(yaml.to_string());
            };
            let key_text = serde_yaml::to_string(&target).map_err(|e| e.to_string())?;
            let entry = render_entry(key_text.trim_end(), value, Some(""), None, newline)?;
            let mut offset = 0;
            let placeholder = yaml.split_inclusive('\n').find_map(|line| {
                let start = offset;
                offset += line.len();
                let content = line.trim_end_matches(['\r', '\n']);
                (content.trim() == "{}").then(|| start..start + content.len())
            });
            if let Some(range) = placeholder.filter(|_| mapping.is_empty()) {
                let mut candidate = yaml.to_string();
                candidate.replace_range(range, &entry);
                vec![candidate]
            } else if yaml.trim().is_empty() {
                vec![entry]
            } else {
                // Appending can change a trailing block scalar's final line break; prepend then.
                vec![
                    format!("{yaml}{newline}{entry}"),
                    format!("{entry}{newline}{yaml}"),
                ]
            }
        }
    };
    candidates
        .into_iter()
        .map(|mut candidate| {
            // A mapping with only comments left would no longer parse as a mapping.
            if expected.is_empty() && !candidate.trim().is_empty() {
                candidate.push_str(newline);
                candidate.push_str("{}");
            }
            candidate
        })
        .find(|candidate| {
            parse_frontmatter_mapping(Some(candidate)).ok().as_ref() == Some(&expected)
        })
        .ok_or_else(unsafe_edit)
}

pub fn rename_yaml_key(yaml: &str, from: &str, to: &str) -> Result<String, String> {
    let unsafe_edit = || format!("Cannot safely rename the '{from}' property in this frontmatter");
    let mapping = parse_frontmatter_mapping(Some(yaml))?;
    let source = Value::String(from.to_string());
    let target = Value::String(to.to_string());
    if mapping.contains_key(&target) {
        return Err(unsafe_edit());
    }
    let block = find_block(yaml, &mapping, &source).ok_or_else(unsafe_edit)?;
    let key_text = serde_yaml::to_string(&target).map_err(|e| e.to_string())?;
    let mut candidate = yaml.to_string();
    candidate.replace_range(
        block.start..block.start + block.key_text.len(),
        key_text.trim_end(),
    );
    let expected: Mapping = mapping
        .into_iter()
        .map(|(key, value)| (if key == source { target.clone() } else { key }, value))
        .collect();
    if parse_frontmatter_mapping(Some(&candidate)).ok().as_ref() != Some(&expected) {
        return Err(unsafe_edit());
    }
    Ok(candidate)
}

pub fn existing_frontmatter_key(markdown: &str, key: &str) -> Result<String, String> {
    let mapping = parse_frontmatter_mapping(split_frontmatter(markdown).0)?;
    if mapping.contains_key(key) {
        return Ok(key.to_string());
    }
    Ok(mapping
        .keys()
        .filter_map(Value::as_str)
        .find(|existing| existing.eq_ignore_ascii_case(key))
        .unwrap_or(key)
        .to_string())
}

/// Sets or removes one top-level frontmatter key while keeping the rest of the note byte-for-byte.
pub fn set_frontmatter_key(
    markdown: &str,
    key: &str,
    value: Option<&Value>,
) -> Result<String, String> {
    let newline = line_ending(markdown);
    let (yaml, _) = split_frontmatter(markdown);
    let Some(yaml) = yaml else {
        if value.is_none() {
            return Ok(markdown.to_string());
        }
        let next_yaml = set_yaml_key("", key, value, newline)?;
        return Ok(format!(
            "---{newline}{next_yaml}{newline}---{newline}{markdown}"
        ));
    };
    let next_yaml = set_yaml_key(yaml, key, value, newline)?;
    if next_yaml == yaml {
        return Ok(markdown.to_string());
    }
    // `split_frontmatter` only matches YAML that starts right after the first line.
    let start = markdown.find('\n').ok_or("Missing frontmatter delimiter")? + 1;
    let mut next = markdown.to_string();
    next.replace_range(start..start + yaml.len(), &next_yaml);
    Ok(next)
}

#[cfg(test)]
mod tests {
    use serde_yaml::Value;

    use super::{existing_frontmatter_key, rename_yaml_key, set_frontmatter_key};

    fn list(items: &[&str]) -> Value {
        Value::Sequence(
            items
                .iter()
                .map(|item| Value::String(item.to_string()))
                .collect(),
        )
    }

    #[test]
    fn replaces_only_the_edited_property() {
        let note = "---\n# heading comment\ntitle: \"Plan\"\ncreated: 2024-01-01\nstatus: todo # lane\ntags:\n  - a\n  - b\n---\n\n\nBody\n";
        let next = set_frontmatter_key(note, "status", Some(&Value::String("done".into())));
        assert_eq!(next.unwrap(), note.replace("status: todo", "status: done"));
        let next = set_frontmatter_key(note, "tags", Some(&list(&["a", "c"])));
        assert_eq!(next.unwrap(), note.replace("  - b", "  - c"));
    }

    #[test]
    fn finds_existing_key_regardless_of_case() {
        let note = "---\nStatus: In progress\nPriority: High\n---\nBody\n";
        assert_eq!(existing_frontmatter_key(note, "status").unwrap(), "Status");
        assert_eq!(existing_frontmatter_key(note, "owner").unwrap(), "owner");
        let both = "---\nStatus: Done\nstatus: todo\n---\nBody\n";
        assert_eq!(existing_frontmatter_key(both, "status").unwrap(), "status");
        assert_eq!(
            existing_frontmatter_key("Body\n", "status").unwrap(),
            "status"
        );
    }

    #[test]
    fn keeps_list_style_and_line_endings() {
        let note = "---\r\ntitle: A\r\nstage: [todo, 'x, y']\r\n---\r\nBody\r\n";
        let next = set_frontmatter_key(note, "stage", Some(&list(&["done", "x, y"]))).unwrap();
        assert_eq!(next, note.replace("[todo, 'x, y']", "[done, \"x, y\"]"));
        let next = set_frontmatter_key(note, "owner", Some(&list(&["me"]))).unwrap();
        assert_eq!(
            next,
            note.replace("x, y']\r\n", "x, y']\r\nowner:\r\n- me\r\n")
        );
    }

    #[test]
    fn adds_frontmatter_and_handles_multiline_values() {
        let next = set_frontmatter_key("Body\n", "status", Some(&Value::String("todo".into())));
        assert_eq!(next.unwrap(), "---\nstatus: todo\n---\nBody\n");
        let note = "---\nsummary: |\n  one\n  two\nstatus: todo\n---\nBody";
        let next = set_frontmatter_key(note, "summary", Some(&Value::String("short".into())));
        assert_eq!(
            next.unwrap(),
            "---\nsummary: short\nstatus: todo\n---\nBody"
        );
        let next = set_frontmatter_key(note, "summary", Some(&Value::String("a\nb".into())));
        assert_eq!(
            next.unwrap(),
            "---\nsummary: |-\n  a\n  b\nstatus: todo\n---\nBody"
        );
    }

    #[test]
    fn renames_only_the_key_text() {
        let yaml = "# top\n\"old name\": # why\n  - a # first\n  - 2\nrating: 5";
        assert_eq!(
            rename_yaml_key(yaml, "old name", "aliases").unwrap(),
            yaml.replace("\"old name\"", "aliases")
        );
        assert!(rename_yaml_key(yaml, "old name", "rating").is_err());
        assert!(rename_yaml_key("{title: A}", "title", "name").is_err());
    }

    #[test]
    fn rejects_layouts_it_cannot_edit_in_place() {
        let flow = "---\n{title: A, status: todo}\n---\nBody";
        assert!(set_frontmatter_key(flow, "status", Some(&Value::String("done".into()))).is_err());
        let anchored = "---\nstatus: &s todo\nnext: *s\n---\nBody";
        assert!(set_frontmatter_key(anchored, "status", Some(&Value::String("x".into()))).is_err());
    }
}

use serde_json::{Map, Value};

use super::timeline::{Timeline, TimelineEntry};
use crate::rel_path::is_markdown_path;

const CITATION_LIMIT: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Citation {
    pub path: String,
    pub snippet: Option<String>,
}

fn parsed(value: Value) -> Value {
    let inner = value
        .as_str()
        .and_then(|text| serde_json::from_str(text).ok());
    inner.unwrap_or(value)
}

fn unpacked(value: &Value) -> Value {
    parsed(parsed(value.clone()))
}

fn cited(entry: &Map<String, Value>) -> Option<Citation> {
    let text = |key: &str| entry.get(key).and_then(Value::as_str);
    let path = ["rel_path", "path", "id"].into_iter().find_map(text)?;
    is_markdown_path(path).then(|| Citation {
        path: path.to_string(),
        snippet: text("snippet").map(ToString::to_string),
    })
}

fn citations_in(payload: &Value) -> Vec<Citation> {
    let payload = unpacked(payload);
    let payload = payload.get("content").map(unpacked).unwrap_or(payload);
    let data = payload
        .get("payload")
        .filter(|inner| inner.is_object())
        .unwrap_or(&payload);
    let Some(data) = data.as_object() else {
        return Vec::new();
    };
    ["results", "files"]
        .into_iter()
        .filter_map(|key| data.get(key)?.as_array())
        .flatten()
        .filter_map(|entry| cited(entry.as_object()?))
        .chain(cited(data).map(|citation| Citation {
            snippet: None,
            ..citation
        }))
        .collect()
}

impl Timeline {
    pub fn citations(&self) -> Vec<Citation> {
        let mut found: Vec<Citation> = Vec::new();
        for entry in self.entries() {
            let TimelineEntry::Citation {
                payload: Some(payload),
            } = entry
            else {
                continue;
            };
            for citation in citations_in(payload) {
                if found.len() == CITATION_LIMIT {
                    return found;
                }
                if !found.iter().any(|known| known.path == citation.path) {
                    found.push(citation);
                }
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai_rig::types::AiStoredToolEvent;
    use serde_json::json;

    fn paths(payloads: Vec<Value>) -> Vec<String> {
        let events: Vec<AiStoredToolEvent> = payloads
            .into_iter()
            .map(|payload| AiStoredToolEvent {
                phase: "result".to_string(),
                payload: Some(payload),
                ..Default::default()
            })
            .collect();
        let citations = Timeline::from_stored(&events).citations();
        citations
            .into_iter()
            .map(|citation| citation.path)
            .collect()
    }

    #[test]
    fn tool_results_name_their_notes_once() {
        let packed = json!({ "content": "{\"results\":[{\"rel_path\":\"a.md\"}]}" });
        let nested = json!({ "payload": { "files": [{ "path": "b.md" }, { "path": "c.png" }] } });
        let single = json!({ "path": "a.md" });
        let written = r#"{"ok":true,"payload":{"path":"AI made.md","bytes_written":53}}"#;
        let twice = json!({ "id": "call_1", "content": json!(written).to_string() });
        let searched = json!({ "results": [{ "id": "d.md", "title": "D", "snippet": "d" }] });
        let nothing = [json!("no JSON"), json!(null)];
        let found = paths(
            [packed, nested, single, twice, searched]
                .into_iter()
                .chain(nothing)
                .collect(),
        );
        assert_eq!(found, ["a.md", "b.md", "AI made.md", "d.md"]);
    }

    #[test]
    fn no_more_than_eight_notes_are_cited() {
        let results: Vec<Value> = (0..12)
            .map(|index| json!({ "path": format!("{index}.md") }))
            .collect();
        assert_eq!(paths(vec![json!({ "results": results })]).len(), 8);
    }
}

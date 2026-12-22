use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use thiserror::Error;

use crate::rel_path::{display_name_from_path, is_markdown_path, normalize_rel_path, parent_dir};

const NOTE_CARD_KIND: &str = "glyph-note";
const AGENT_CANVAS_VERSION: u64 = 1;

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[error("Invalid glyphCanvas data")]
pub struct InvalidAgentCanvas;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AgentCanvasNode {
    pub id: String,
    pub label: String,
    #[serde(rename = "notePath", deserialize_with = "Option::deserialize")]
    pub note_path: Option<String>,
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgentCanvasEdge {
    pub from: String,
    pub to: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub label: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AgentCanvas {
    pub version: u64,
    pub nodes: Vec<AgentCanvasNode>,
    pub edges: Vec<AgentCanvasEdge>,
}

fn linked_note_path(path: &str) -> Option<String> {
    let path = normalize_rel_path(path);
    let is_note = is_markdown_path(&path) && !path.split('/').any(|part| part == "..");
    is_note.then_some(path)
}

pub fn canvas_element_note_path(element: &Value) -> Option<String> {
    let glyph = &element["customData"]["glyph"];
    if glyph["kind"] != NOTE_CARD_KIND {
        return None;
    }
    linked_note_path(glyph["path"].as_str()?)
}

pub fn note_card_data(path: &str) -> Value {
    json!({ "glyph": { "kind": NOTE_CARD_KIND, "path": path, "version": 1 } })
}

pub fn note_card_label(path: &str) -> String {
    let name = display_name_from_path(path);
    match parent_dir(path) {
        "" => name.to_string(),
        folder => format!("{name}\n{folder}"),
    }
}

impl AgentCanvas {
    pub fn parse(text: &str) -> Result<Option<Self>, InvalidAgentCanvas> {
        let Ok(mut document) = serde_json::from_str::<Value>(text) else {
            return Ok(None);
        };
        let Some(canvas) = document.get_mut("glyphCanvas").map(Value::take) else {
            return Ok(None);
        };
        let mut canvas: Self = serde_json::from_value(canvas).map_err(|_| InvalidAgentCanvas)?;
        for node in &mut canvas.nodes {
            if let Some(path) = &node.note_path {
                node.note_path = Some(linked_note_path(path).ok_or(InvalidAgentCanvas)?);
            }
        }
        let ids: HashSet<&str> = canvas.nodes.iter().map(|node| node.id.as_str()).collect();
        let is_valid = canvas.version == AGENT_CANVAS_VERSION
            && ids.len() == canvas.nodes.len()
            && canvas
                .edges
                .iter()
                .all(|edge| ids.contains(edge.from.as_str()) && ids.contains(edge.to.as_str()));
        if is_valid {
            Ok(Some(canvas))
        } else {
            Err(InvalidAgentCanvas)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(edge_end: &str, note_path: &str) -> String {
        json!({
            "type": "excalidraw",
            "glyphCanvas": {
                "version": 1,
                "nodes": [
                    { "id": "a", "label": "A", "notePath": note_path, "x": 1, "y": 2.5 },
                    { "id": "b", "label": "B", "notePath": null, "x": 3, "y": 4 },
                ],
                "edges": [{ "from": "a", "to": edge_end, "label": null }],
            }
        })
        .to_string()
    }

    #[test]
    fn reads_the_agent_format() {
        let canvas = AgentCanvas::parse(&document("b", "/Work/plan.md"))
            .unwrap()
            .unwrap();
        assert_eq!(canvas.nodes[0].note_path.as_deref(), Some("Work/plan.md"));
        assert_eq!(canvas.edges[0].to, "b");
        assert_eq!(AgentCanvas::parse(r#"{"elements":[]}"#), Ok(None));
    }

    #[test]
    fn refuses_a_canvas_it_would_lose_parts_of() {
        for text in [
            document("missing", "plan.md"),
            document("b", "../plan.md"),
            document("b", "plan.png"),
            document("b", "plan.md").replace(r#""label":"B","#, ""),
            document("b", "plan.md").replace(r#""notePath":null,"#, ""),
            document("b", "plan.md").replace(r#""id":"b""#, r#""id":"a""#),
        ] {
            assert_eq!(AgentCanvas::parse(&text), Err(InvalidAgentCanvas), "{text}");
        }
    }

    #[test]
    fn note_cards_point_at_their_note() {
        let element = json!({ "customData": note_card_data("Work/plan.md") });
        assert_eq!(
            canvas_element_note_path(&element).as_deref(),
            Some("Work/plan.md")
        );
        assert_eq!(
            canvas_element_note_path(&json!({ "customData": null })),
            None
        );
        assert_eq!(note_card_label("Work/plan.md"), "plan\nWork");
    }
}

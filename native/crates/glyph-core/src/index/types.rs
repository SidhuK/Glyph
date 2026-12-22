use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
pub struct SearchResult {
    pub id: String,
    pub title: String,
    pub snippet: String,
    pub score: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub match_index: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub match_query: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

#[derive(Clone, Debug, Serialize)]
pub struct IndexRebuildResult {
    pub indexed: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct IndexProgress {
    pub completed: usize,
    pub total: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct BacklinkItem {
    pub id: String,
    pub title: String,
    pub updated: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LocalConnectionsNode {
    pub id: String,
    pub title: String,
    pub is_center: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct LocalConnectionsEdge {
    pub source: String,
    pub target: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LocalConnectionsTagNode {
    pub id: String,
    pub title: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct LocalConnectionsTagEdge {
    pub tag_id: String,
    pub note_id: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct LocalNoteConnections {
    pub center: LocalConnectionsNode,
    pub nodes: Vec<LocalConnectionsNode>,
    pub edges: Vec<LocalConnectionsEdge>,
    pub tags: Vec<LocalConnectionsTagNode>,
    pub tag_edges: Vec<LocalConnectionsTagEdge>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SpaceConnectionsNode {
    pub id: String,
    pub title: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpaceConnectionKind {
    Link,
    Relationship,
}

#[derive(Clone, Debug, Serialize)]
pub struct SpaceConnectionsEdge {
    pub from_id: String,
    pub to_id: String,
    pub kind: SpaceConnectionKind,
    pub weight: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct SpaceConnectionsTagNode {
    pub id: String,
    pub title: String,
    pub note_count: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct SpaceConnectionsTagEdge {
    pub tag_id: String,
    pub note_id: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct SpaceConnections {
    pub nodes: Vec<SpaceConnectionsNode>,
    pub edges: Vec<SpaceConnectionsEdge>,
    pub tags: Vec<SpaceConnectionsTagNode>,
    pub tag_edges: Vec<SpaceConnectionsTagEdge>,
}

#[derive(Clone, Debug, Serialize)]
pub struct NoteActivityItem {
    pub note_path: String,
    pub created: String,
    pub updated: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct TagCount {
    pub tag: String,
    pub direct_count: u32,
    pub total_count: u32,
    pub depth: u32,
    pub is_explicit: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct PersonCount {
    pub handle: String,
    pub count: u32,
}

use serde::Serialize;
use serde_json::Value;
use std::collections::HashSet;

pub const MIN_SPLIT_RATIO: f64 = 0.1;
pub const MAX_SPLIT_RATIO: f64 = 0.9;
pub const DEFAULT_SPLIT_RATIO: f64 = 0.5;
pub const PRIMARY_EDITOR_PANE_ID: &str = "editor-pane-primary";
const MAX_SPLIT_DEPTH: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SplitDirection {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitEdge {
    Top,
    Right,
    Bottom,
    Left,
}

impl SplitEdge {
    fn direction(self) -> SplitDirection {
        match self {
            Self::Left | Self::Right => SplitDirection::Horizontal,
            Self::Top | Self::Bottom => SplitDirection::Vertical,
        }
    }

    fn puts_new_pane_first(self) -> bool {
        matches!(self, Self::Left | Self::Top)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SplitBranch {
    pub id: String,
    pub direction: SplitDirection,
    pub ratio: f64,
    pub first: Box<SplitNode>,
    pub second: Box<SplitNode>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum SplitNode {
    Pane {
        #[serde(rename = "paneId")]
        pane_id: String,
    },
    Split(SplitBranch),
}

impl Default for SplitNode {
    fn default() -> Self {
        Self::pane(PRIMARY_EDITOR_PANE_ID)
    }
}

impl SplitNode {
    pub fn pane(pane_id: impl Into<String>) -> Self {
        Self::Pane {
            pane_id: pane_id.into(),
        }
    }

    pub fn pane_ids(&self) -> Vec<&str> {
        match self {
            Self::Pane { pane_id } => vec![pane_id],
            Self::Split(branch) => {
                let mut ids = branch.first.pane_ids();
                ids.extend(branch.second.pane_ids());
                ids
            }
        }
    }

    pub fn first_pane_id(&self) -> &str {
        match self {
            Self::Pane { pane_id } => pane_id,
            Self::Split(branch) => branch.first.first_pane_id(),
        }
    }

    pub fn split_pane(
        &mut self,
        target: &str,
        new_pane_id: &str,
        split_id: &str,
        edge: SplitEdge,
    ) -> bool {
        match self {
            Self::Pane { pane_id } if pane_id == target => {
                let current = Self::pane(target);
                let added = Self::pane(new_pane_id);
                let (first, second) = if edge.puts_new_pane_first() {
                    (added, current)
                } else {
                    (current, added)
                };
                *self = Self::Split(SplitBranch {
                    id: split_id.to_string(),
                    direction: edge.direction(),
                    ratio: DEFAULT_SPLIT_RATIO,
                    first: Box::new(first),
                    second: Box::new(second),
                });
                true
            }
            Self::Pane { .. } => false,
            Self::Split(branch) => {
                branch.first.split_pane(target, new_pane_id, split_id, edge)
                    || branch
                        .second
                        .split_pane(target, new_pane_id, split_id, edge)
            }
        }
    }

    pub fn without_pane(self, target: &str) -> Option<Self> {
        match self {
            Self::Pane { pane_id } => (pane_id != target).then_some(Self::Pane { pane_id }),
            Self::Split(branch) => {
                let first = branch.first.without_pane(target);
                let second = branch.second.without_pane(target);
                match (first, second) {
                    (Some(first), Some(second)) => Some(Self::Split(SplitBranch {
                        id: branch.id,
                        direction: branch.direction,
                        ratio: branch.ratio,
                        first: Box::new(first),
                        second: Box::new(second),
                    })),
                    (first, second) => first.or(second),
                }
            }
        }
    }

    pub fn set_split_ratio(&mut self, split_id: &str, ratio: f64) -> bool {
        match self {
            Self::Split(branch) if branch.id == split_id => {
                if ratio.is_finite() {
                    branch.ratio = ratio.clamp(MIN_SPLIT_RATIO, MAX_SPLIT_RATIO);
                }
                true
            }
            Self::Split(branch) => {
                branch.first.set_split_ratio(split_id, ratio)
                    || branch.second.set_split_ratio(split_id, ratio)
            }
            Self::Pane { .. } => false,
        }
    }

    pub fn from_json(value: &Value) -> Option<Self> {
        LayoutReader::default().read(value, 0)
    }
}

#[derive(Default)]
struct LayoutReader {
    pane_ids: HashSet<String>,
    split_ids: HashSet<String>,
}

impl LayoutReader {
    fn read(&mut self, value: &Value, depth: usize) -> Option<SplitNode> {
        if depth > MAX_SPLIT_DEPTH {
            return None;
        }
        let text = |key: &str| {
            value
                .get(key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|text| !text.is_empty())
        };
        match text("type")? {
            "pane" => {
                let pane_id = text("paneId")?;
                self.pane_ids
                    .insert(pane_id.to_string())
                    .then(|| SplitNode::pane(pane_id))
            }
            "split" => {
                let id = text("id")?.to_string();
                let direction = match text("direction")? {
                    "horizontal" => SplitDirection::Horizontal,
                    "vertical" => SplitDirection::Vertical,
                    _ => return None,
                };
                let ratio = value.get("ratio")?.as_f64()?;
                if !self.split_ids.insert(id.clone()) {
                    return None;
                }
                let first = self.read(value.get("first")?, depth + 1)?;
                let second = self.read(value.get("second")?, depth + 1)?;
                Some(SplitNode::Split(SplitBranch {
                    id,
                    direction,
                    ratio: ratio.clamp(MIN_SPLIT_RATIO, MAX_SPLIT_RATIO),
                    first: Box::new(first),
                    second: Box::new(second),
                }))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn splits_resizes_and_removes_panes() {
        let mut layout = SplitNode::default();
        assert!(layout.split_pane(PRIMARY_EDITOR_PANE_ID, "left", "s1", SplitEdge::Left));
        assert!(layout.split_pane("left", "below", "s2", SplitEdge::Bottom));
        assert!(!layout.split_pane("missing", "x", "s3", SplitEdge::Right));
        assert_eq!(layout.pane_ids(), ["left", "below", PRIMARY_EDITOR_PANE_ID]);
        assert!(layout.set_split_ratio("s2", 2.0));
        let saved = serde_json::to_value(&layout).unwrap();
        assert_eq!(saved["first"]["ratio"], json!(MAX_SPLIT_RATIO));
        assert_eq!(saved["first"]["direction"], json!("vertical"));
        assert_eq!(
            saved["second"],
            json!({"type": "pane", "paneId": PRIMARY_EDITOR_PANE_ID})
        );
        assert_eq!(SplitNode::from_json(&saved), Some(layout.clone()));
        let layout = layout.without_pane("left").unwrap();
        assert_eq!(layout.pane_ids(), ["below", PRIMARY_EDITOR_PANE_ID]);
        let layout = layout.without_pane("below").unwrap();
        assert_eq!(layout, SplitNode::default());
        assert_eq!(layout.without_pane(PRIMARY_EDITOR_PANE_ID), None);
    }

    #[test]
    fn rejects_a_saved_layout_with_repeated_panes() {
        let pane = json!({"type": "pane", "paneId": "a"});
        let layout = json!({
            "type": "split", "id": "s", "direction": "vertical", "ratio": 0.5,
            "first": pane, "second": pane,
        });
        assert_eq!(SplitNode::from_json(&layout), None);
    }
}

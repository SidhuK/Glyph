use serde::Serialize;
use serde_json::Value;

use super::parse::rounded_between;

pub const CONNECTIONS_GRAPH_SLIDER_MAX: u32 = 100;
pub const CONNECTIONS_GRAPH_MIN_CONNECTIONS_MAX: u32 = 12;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionsGraphOptions {
    pub node_size: u32,
    pub link_opacity: u32,
    pub link_thickness: u32,
    pub label_zoom_threshold: u32,
    pub hide_orphan_nodes: bool,
    pub min_connections: u32,
}

impl Default for ConnectionsGraphOptions {
    fn default() -> Self {
        Self {
            node_size: 20,
            link_opacity: 72,
            link_thickness: 40,
            label_zoom_threshold: 0,
            hide_orphan_nodes: false,
            min_connections: 0,
        }
    }
}

impl ConnectionsGraphOptions {
    pub(crate) fn from_value(value: &Value) -> Option<Self> {
        let source = value.as_object()?;
        let defaults = Self::default();
        let number = |key: &str, fallback: u32, max: u32| {
            source
                .get(key)
                .and_then(|value| rounded_between(value, 0, max))
                .unwrap_or(fallback)
        };
        let slider = |key: &str, fallback| number(key, fallback, CONNECTIONS_GRAPH_SLIDER_MAX);
        Some(Self {
            node_size: slider("nodeSize", defaults.node_size),
            link_opacity: slider("linkOpacity", defaults.link_opacity),
            link_thickness: slider("linkThickness", defaults.link_thickness),
            label_zoom_threshold: slider("labelZoomThreshold", defaults.label_zoom_threshold),
            hide_orphan_nodes: source
                .get("hideOrphanNodes")
                .and_then(Value::as_bool)
                .unwrap_or(defaults.hide_orphan_nodes),
            min_connections: number(
                "minConnections",
                defaults.min_connections,
                CONNECTIONS_GRAPH_MIN_CONNECTIONS_MAX,
            ),
        })
    }

    pub fn node_size_scale(&self) -> f32 {
        unit_scale(self.node_size, 0.45, 2.0)
    }

    pub fn link_opacity_value(&self) -> f32 {
        unit_scale(self.link_opacity, 0.07, 0.55)
    }

    pub fn link_thickness_scale(&self) -> f32 {
        unit_scale(self.link_thickness, 0.5, 1.8)
    }
}

fn unit_scale(value: u32, min: f32, max: f32) -> f32 {
    min + value.min(100) as f32 / 100.0 * (max - min)
}

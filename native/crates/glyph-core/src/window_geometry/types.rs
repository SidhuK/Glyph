use serde::{Deserialize, Serialize};

pub const WINDOW_GEOMETRY_STORE_VERSION: u32 = 2;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct WindowGeometryRecord {
    pub version: u32,
    pub width: f64,
    pub height: f64,
    pub x: f64,
    pub y: f64,
    pub previous_x: f64,
    pub previous_y: f64,
    pub maximized: bool,
    pub fullscreen: bool,
}

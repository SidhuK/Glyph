pub mod store;
pub mod types;

use crate::Core;

use store::{load_record, save_record, store_path};
pub use types::{WindowGeometryRecord, WINDOW_GEOMETRY_STORE_VERSION};

pub const MIN_INNER_WIDTH: f64 = 680.0;
pub const MIN_INNER_HEIGHT: f64 = 460.0;
pub const DEFAULT_INNER_WIDTH: f64 = 800.0;
pub const DEFAULT_INNER_HEIGHT: f64 = 600.0;

const MIN_VISIBLE_WIDTH: f64 = 200.0;
const MIN_VISIBLE_HEIGHT: f64 = 80.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

fn intersection(window: Rect, monitor: Rect) -> Option<Rect> {
    let left = window.x.max(monitor.x);
    let top = window.y.max(monitor.y);
    let right = (window.x + window.width).min(monitor.x + monitor.width);
    let bottom = (window.y + window.height).min(monitor.y + monitor.height);
    if right <= left || bottom <= top {
        return None;
    }
    Some(Rect {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    })
}

fn has_visible_area(
    window: Rect,
    monitor: Rect,
    min_visible_width: f64,
    min_visible_height: f64,
) -> bool {
    intersection(window, monitor).is_some_and(|visible| {
        visible.width >= min_visible_width && visible.height >= min_visible_height
    })
}

fn is_valid_size(width: f64, height: f64) -> bool {
    width >= MIN_INNER_WIDTH && height >= MIN_INNER_HEIGHT
}

pub fn restore_position(record: &WindowGeometryRecord) -> (f64, f64) {
    if record.maximized || record.fullscreen {
        (record.previous_x, record.previous_y)
    } else {
        (record.x, record.y)
    }
}

pub fn should_restore(record: &WindowGeometryRecord, monitors: &[Rect]) -> bool {
    let (x, y) = restore_position(record);
    let window = Rect {
        x,
        y,
        width: record.width,
        height: record.height,
    };
    is_valid_size(window.width, window.height)
        && monitors.iter().any(|monitor| {
            has_visible_area(window, *monitor, MIN_VISIBLE_WIDTH, MIN_VISIBLE_HEIGHT)
        })
}

pub fn update_position(record: &mut WindowGeometryRecord, x: f64, y: f64) {
    if record.x == x && record.y == y {
        return;
    }
    record.previous_x = record.x;
    record.previous_y = record.y;
    record.x = x;
    record.y = y;
}

pub fn window_geometry_load(core: &Core) -> Result<Option<WindowGeometryRecord>, String> {
    load_record(&store_path(core.config_dir())?)
}

pub fn window_geometry_save(core: &Core, record: &WindowGeometryRecord) -> Result<(), String> {
    save_record(&store_path(core.config_dir())?, record)
}

#[cfg(test)]
mod tests {
    use super::{has_visible_area, Rect, MIN_VISIBLE_HEIGHT, MIN_VISIBLE_WIDTH};

    #[test]
    fn geometry_is_invalid_when_fully_off_screen() {
        let monitor = Rect {
            x: 0.0,
            y: 0.0,
            width: 1440.0,
            height: 900.0,
        };
        let window = Rect {
            x: 3000.0,
            y: 3000.0,
            width: 680.0,
            height: 460.0,
        };
        assert!(!has_visible_area(
            window,
            monitor,
            MIN_VISIBLE_WIDTH,
            MIN_VISIBLE_HEIGHT,
        ));
    }

    #[test]
    fn geometry_is_valid_when_partially_visible() {
        let monitor = Rect {
            x: 0.0,
            y: 0.0,
            width: 1440.0,
            height: 900.0,
        };
        let window = Rect {
            x: -100.0,
            y: 50.0,
            width: 900.0,
            height: 700.0,
        };
        assert!(has_visible_area(
            window,
            monitor,
            MIN_VISIBLE_WIDTH,
            MIN_VISIBLE_HEIGHT,
        ));
    }
}

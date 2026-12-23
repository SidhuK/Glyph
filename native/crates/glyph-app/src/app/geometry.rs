use glyph_core::{
    api::{WindowGeometryRecord, window_geometry_load, window_geometry_save},
    window_geometry::{
        Rect, WINDOW_GEOMETRY_STORE_VERSION, restore_position, should_restore, update_position,
    },
};
use gpui::{App, Bounds, DisplayId, Global, Pixels, Window, WindowBounds, point, px, size};

use super::core;
use crate::{
    platform::{Screen, global_bounds, screens},
    windows::is_hidden,
};

#[derive(Default)]
struct MainWindowGeometry {
    record: Option<WindowGeometryRecord>,
    is_changed: bool,
}

impl Global for MainWindowGeometry {}

fn rect(bounds: Bounds<Pixels>) -> Rect {
    Rect {
        x: bounds.origin.x.as_f32().into(),
        y: bounds.origin.y.as_f32().into(),
        width: bounds.size.width.as_f32().into(),
        height: bounds.size.height.as_f32().into(),
    }
}

pub fn saved_bounds(cx: &mut App) -> Option<(WindowBounds, Option<DisplayId>)> {
    let record = match window_geometry_load(core(cx)) {
        Ok(record) => record?,
        Err(error) => {
            tracing::error!(%error, "could not read the window position");
            return None;
        }
    };
    let areas: Vec<Rect> = screens(cx)
        .iter()
        .map(|screen| rect(screen.frame))
        .collect();
    if !should_restore(&record, &areas) {
        return None;
    }
    let (x, y) = restore_position(&record);
    let bounds = Bounds::new(
        point(px(x as f32), px(y as f32)),
        size(px(record.width as f32), px(record.height as f32)),
    );
    let screen = Screen::holding(bounds, cx);
    let bounds = screen.map_or(bounds, |screen| screen.from_global(bounds));
    let restored = match (record.fullscreen, record.maximized) {
        (true, _) => WindowBounds::Fullscreen(bounds),
        (false, true) => WindowBounds::Maximized(bounds),
        (false, false) => WindowBounds::Windowed(bounds),
    };
    cx.set_global(MainWindowGeometry {
        record: Some(record),
        is_changed: false,
    });
    Some((restored, screen.map(|screen| screen.id)))
}

pub fn follow_geometry(window: &Window, cx: &mut App) {
    if is_hidden(window.window_handle().window_id(), cx) {
        return;
    }
    let shown = window.window_bounds();
    let moved_by = global_bounds(window, cx).origin - window.bounds().origin;
    let rect = |bounds: Bounds<Pixels>| rect(Bounds::new(bounds.origin + moved_by, bounds.size));
    let (bounds, maximized, fullscreen) = match shown {
        WindowBounds::Windowed(bounds) => (rect(bounds), false, false),
        WindowBounds::Maximized(bounds) => (rect(bounds), true, false),
        WindowBounds::Fullscreen(bounds) => (rect(bounds), false, true),
    };
    let geometry = cx.default_global::<MainWindowGeometry>();
    let mut record = geometry.record.clone().unwrap_or(WindowGeometryRecord {
        version: WINDOW_GEOMETRY_STORE_VERSION,
        width: bounds.width,
        height: bounds.height,
        x: bounds.x,
        y: bounds.y,
        previous_x: bounds.x,
        previous_y: bounds.y,
        maximized,
        fullscreen,
    });
    record.maximized = maximized;
    record.fullscreen = fullscreen;
    record.width = bounds.width;
    record.height = bounds.height;
    if maximized || fullscreen {
        record.previous_x = bounds.x;
        record.previous_y = bounds.y;
    } else {
        update_position(&mut record, bounds.x, bounds.y);
    }
    if geometry.record.as_ref() != Some(&record) {
        geometry.record = Some(record);
        geometry.is_changed = true;
    }
}

pub fn keep_geometry(cx: &mut App) {
    let geometry = cx.default_global::<MainWindowGeometry>();
    if !std::mem::take(&mut geometry.is_changed) {
        return;
    }
    if let Some(record) = geometry.record.clone()
        && let Err(error) = window_geometry_save(core(cx), &record)
    {
        tracing::error!(%error, "could not save the window position");
    }
}

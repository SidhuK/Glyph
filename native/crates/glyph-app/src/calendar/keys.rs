use glyph_core::dates::month_grid::{GridKey, date_for_grid_key};
use gpui::{Context, KeyDownEvent, Window};

use super::view::Calendar;

fn grid_key(key: &str) -> Option<GridKey> {
    Some(match key {
        "left" => GridKey::Left,
        "right" => GridKey::Right,
        "up" => GridKey::Up,
        "down" => GridKey::Down,
        "home" => GridKey::Home,
        "end" => GridKey::End,
        "pageup" => GridKey::PageUp,
        "pagedown" => GridKey::PageDown,
        _ => return None,
    })
}

impl Calendar {
    pub(super) fn pressed(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.day_focus.is_focused(window) {
            return;
        }
        let from = self.tab_stop(cx);
        match event.keystroke.key.as_str() {
            "enter" | "space" => self.select(from, window, cx),
            key => {
                let Some(key) = grid_key(key) else {
                    return;
                };
                self.focus_on(date_for_grid_key(key, from, self.week_start()), window, cx);
            }
        }
        cx.stop_propagation();
    }
}

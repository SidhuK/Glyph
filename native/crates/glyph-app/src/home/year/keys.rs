use chrono::NaiveDate;
use glyph_core::{
    activity::DaySpan,
    dates::month_grid::{GridKey, date_for_grid_key, week_start_for},
};
use gpui::{Context, KeyDownEvent, Window};

use super::tray::YearTray;
use crate::i18n::app_language;

fn grid_key(key: &str) -> Option<GridKey> {
    Some(match key {
        "left" => GridKey::Up,
        "right" => GridKey::Down,
        "up" => GridKey::Left,
        "down" => GridKey::Right,
        "home" => GridKey::Home,
        "end" => GridKey::End,
        "pageup" => GridKey::PageUp,
        "pagedown" => GridKey::PageDown,
        _ => return None,
    })
}

impl YearTray {
    pub(super) fn tab_stop(&self) -> Option<NaiveDate> {
        let year = self.year.as_ref()?;
        let picked = self.span.map(|span| span.from);
        [self.focused, picked, Some(year.today)]
            .into_iter()
            .flatten()
            .find(|date| year.shows_day(*date))
            .or_else(|| year.heatmap.span().map(|span| span.to))
    }

    pub(super) fn pressed_in_grid(
        &mut self,
        event: &KeyDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(from) = self.tab_stop() else {
            return;
        };
        match event.keystroke.key.as_str() {
            "enter" | "space" => self.choose(DaySpan::between(from, from), cx),
            key => {
                let Some(key) = grid_key(key) else {
                    return;
                };
                let next = date_for_grid_key(key, from, week_start_for(app_language()));
                if self.year.as_ref().is_some_and(|year| year.shows_day(next)) {
                    self.focused = Some(next);
                    self.hovered = Some(next);
                }
            }
        }
        cx.stop_propagation();
        cx.notify();
    }
}

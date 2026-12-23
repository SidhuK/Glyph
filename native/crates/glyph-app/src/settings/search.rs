use std::time::Duration;

use glyph_core::settings::{SettingsSearchEntry, SettingsSearchFilter, settings_search_entries};
use gpui::{Context, Focusable as _, Keystroke, SharedString, Subscription, Window, point, px};

use super::dialog::SettingsDialog;
use crate::i18n::AppText;

const HIGHLIGHT: Duration = Duration::from_millis(1600);

impl SettingsDialog {
    pub(super) fn listen_for_keys(window: &Window, cx: &mut Context<Self>) -> Subscription {
        let dialog = cx.entity().downgrade();
        let handle = window.window_handle();
        cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != handle || event.keystroke.is_ime_in_progress() {
                return;
            }
            let handled = dialog
                .update(cx, |dialog, cx| {
                    dialog.pressed(&event.keystroke, window, cx)
                })
                .unwrap_or(false);
            if handled {
                window.prevent_default();
                cx.stop_propagation();
            }
        })
    }

    fn pressed(&mut self, key: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let focus = self.focus_handle(cx);
        let is_recording = self.rows.read(cx).is_recording;
        if !self.is_open() || is_recording || !focus.contains_focused(window, cx) {
            return false;
        }
        let modifiers = key.modifiers;
        if key.key == "f" && modifiers.platform && modifiers.number_of_modifiers() == 1 {
            self.search.update(cx, |search, cx| {
                search.focus(window, cx);
                search.select_all(window, cx);
            });
            return true;
        }
        let in_search = self.search.focus_handle(cx).is_focused(window);
        if !in_search || modifiers.number_of_modifiers() > 0 {
            return false;
        }
        match key.key.as_str() {
            "enter" => {
                self.reveal_first_match(cx);
                true
            }
            "escape" if !self.query(cx).is_empty() => {
                self.clear_query(window, cx);
                true
            }
            _ => false,
        }
    }

    pub(super) fn query(&self, cx: &gpui::App) -> SharedString {
        self.search.read(cx).value()
    }

    pub(super) fn clear_query(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |search, cx| {
            search.set_value("", window, cx);
            search.focus(window, cx);
        });
        self.typed(cx);
    }

    pub(super) fn typed(&mut self, cx: &mut Context<Self>) {
        let filter =
            SettingsSearchFilter::new(&settings_search_entries(&AppText), &self.query(cx), |tab| {
                Self::is_visible(tab, cx)
            });
        let active = self.active_tab(cx);
        if let Some(filter) = &filter
            && let (Some(first), false) = (filter.matches.first(), filter.has_tab(active))
        {
            self.tab = first.tab;
        }
        self.rows.update(cx, |rows, cx| {
            rows.filter = filter;
            cx.notify();
        });
        cx.notify();
    }

    pub(super) fn reveal_first_match(&mut self, cx: &mut Context<Self>) {
        let filter = self.rows.read(cx).filter.as_ref();
        if let Some(first) = filter.and_then(|filter| filter.matches.first()).cloned() {
            self.reveal_entry(&first, cx);
        }
    }

    pub fn reveal_entry(&mut self, entry: &SettingsSearchEntry, cx: &mut Context<Self>) {
        self.tab = entry.tab;
        self.reveal = Some(entry.id.clone().into());
        cx.notify();
    }

    pub(super) fn follow_reveal(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.reveal.clone() else {
            return;
        };
        let Some(row) = self.rows.read(cx).position(&id) else {
            return;
        };
        self.reveal = None;
        let distance = row.center().y - self.scroll.bounds().center().y;
        let lowest = -self.scroll.max_offset().y;
        let top = (self.scroll.offset().y - distance).min(px(0.)).max(lowest);
        self.scroll.set_offset(point(px(0.), top));
        self.rows.update(cx, |rows, _| rows.target = Some(id));
        self.highlight = Some(cx.spawn(async move |dialog, cx| {
            cx.background_executor().timer(HIGHLIGHT).await;
            let cleared = dialog.update(cx, |dialog, cx| {
                dialog.rows.update(cx, |rows, _| rows.target = None);
                cx.notify();
            });
            if let Err(error) = cleared {
                tracing::debug!(%error, "settings closed while a setting was highlighted");
            }
        }));
        cx.notify();
    }
}

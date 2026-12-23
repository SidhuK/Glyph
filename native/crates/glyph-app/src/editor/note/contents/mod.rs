mod panels;
mod rail;

use std::{sync::Arc, time::Duration};

use gpui::{App, Context, FocusHandle, KeyDownEvent, Pixels, Subscription, Task, Window, px};
use markraft_core::projection::Projection;

use super::NoteEditor;
use crate::editor::present::Heading;

const NARROW: Pixels = px(860.);
const PREVIEW_LENGTH: usize = 150;
const LEAVE_DELAY: Duration = Duration::from_millis(120);
const ACTIVE_WITHIN: Pixels = px(120.);
const ACTIVE_SHARE: f32 = 0.28;

pub(in crate::editor::note) struct Contents {
    focus: FocusHandle,
    headings: Arc<[Heading]>,
    of: Option<Arc<Projection>>,
    hovered: Option<usize>,
    open: bool,
    covered: bool,
    leaving: Option<Task<()>>,
}

impl Contents {
    pub(super) fn new(cx: &mut Context<NoteEditor>) -> Self {
        Self {
            focus: cx.focus_handle().tab_stop(true),
            headings: Arc::default(),
            of: None,
            hovered: None,
            open: false,
            covered: false,
            leaving: None,
        }
    }
}

fn shortened(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match text.char_indices().nth(PREVIEW_LENGTH) {
        Some((end, _)) => format!("{}...", text[..end].trim_end()),
        None => text,
    }
}

impl NoteEditor {
    pub(super) fn follow_contents_focus(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> [Subscription; 2] {
        let focus = &self.contents.focus;
        let gained = cx.on_focus(focus, window, |note, window, cx| {
            let headings = note.headings(window, cx);
            let active = note.active_heading(&headings, window, cx);
            note.contents_hovered(Some(active.unwrap_or_default()), cx);
        });
        let lost = cx.on_blur(focus, window, |note, _, cx| {
            note.contents.open = false;
            note.contents.hovered = None;
            cx.notify();
        });
        [gained, lost]
    }

    fn contents_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let headings = self.headings(window, cx);
        let last = headings.len().saturating_sub(1);
        let at = self.contents.hovered.unwrap_or_default().min(last);
        match event.keystroke.key.as_str() {
            "up" => self.contents_hovered(Some(at.saturating_sub(1)), cx),
            "down" => self.contents_hovered(Some((at + 1).min(last)), cx),
            "home" => self.contents_hovered(Some(0), cx),
            "end" => self.contents_hovered(Some(last), cx),
            "enter" | "space" => {
                if let Some(heading) = headings.get(at) {
                    let active = self.active_heading(&headings, window, cx) == Some(at);
                    self.contents_pressed(heading, active, window, cx);
                }
            }
            "escape" => {
                self.contents.open = false;
                self.focus_text(window, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn contents_pressed(
        &mut self,
        heading: &Heading,
        active: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if active {
            self.contents.open = !self.contents.open;
            cx.notify();
        } else {
            self.contents_picked(heading, window, cx);
        }
    }

    pub fn headings(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Arc<[Heading]> {
        let Some(presenter) = self.presenter.clone() else {
            return Arc::default();
        };
        let facts = presenter.facts();
        let same = match (&self.contents.of, &facts.projection) {
            (Some(held), Some(shown)) => Arc::ptr_eq(held, shown),
            (held, shown) => held.is_none() && shown.is_none(),
        };
        if !same {
            self.contents.of.clone_from(&facts.projection);
            self.contents.headings = facts.headings();
        }
        let newest = self.view.as_ref().map(|view| view.read(cx).projection());
        let behind = match (newest, &facts.projection) {
            (Some(newest), Some(shown)) => !Arc::ptr_eq(&newest, shown),
            (newest, _) => newest.is_some(),
        };
        if behind {
            let note = cx.weak_entity();
            window.on_next_frame(move |_, cx| {
                note.update(cx, |_, cx| cx.notify()).ok();
            });
        }
        self.contents.headings.clone()
    }

    pub fn active_heading(&self, headings: &[Heading], window: &Window, cx: &App) -> Option<usize> {
        let (view, presenter) = (self.view.as_ref()?.read(cx), self.presenter.as_ref()?);
        let facts = presenter.facts();
        let reach = (window.viewport_size().height * ACTIVE_SHARE).min(ACTIVE_WITHIN);
        let limit = view.scroll_offset().max(px(0.)) + reach;
        let above = headings.partition_point(|heading| view.line_top(heading.line) <= limit);
        (0..above)
            .rev()
            .find(|index| !facts.flow.is_hidden(headings[*index].line))
    }

    pub fn cover_contents(&mut self, covered: bool, cx: &mut Context<Self>) {
        if self.contents.covered != covered {
            self.contents.covered = covered;
            cx.notify();
        }
    }

    fn shows_contents(&self, window: &Window) -> bool {
        self.settings.contents
            && !self.settings.zen
            && !self.contents.covered
            && !self.mode.is_raw()
            && self.options.surface.has_ribbon()
            && window.viewport_size().width > NARROW
    }

    fn preview_of(&self, headings: &[Heading], index: usize) -> Option<String> {
        let facts = self.presenter.as_ref()?.facts();
        let from = headings.get(index)?.line + 1;
        let end = headings.get(index + 1).map(|next| next.line);
        let mut text = String::new();
        for line in from..end.unwrap_or(usize::MAX) {
            if facts.line(line).is_none() || text.chars().count() > PREVIEW_LENGTH {
                break;
            }
            text.push(' ');
            text.push_str(&facts.visible_text(line));
        }
        let text = shortened(&text);
        (!text.is_empty()).then_some(text)
    }

    fn contents_hovered(&mut self, hovered: Option<usize>, cx: &mut Context<Self>) {
        if hovered.is_some() {
            self.contents.leaving = None;
            if self.contents.hovered != hovered {
                self.contents.hovered = hovered;
                cx.notify();
            }
            return;
        }
        self.contents.leaving = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LEAVE_DELAY).await;
            this.update(cx, |note, cx| {
                note.contents.hovered = None;
                cx.notify();
            })
            .ok();
        }));
    }

    fn contents_picked(&mut self, heading: &Heading, window: &mut Window, cx: &mut Context<Self>) {
        self.contents.open = false;
        self.jump_to_heading(heading.before, window, cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::shortened;

    #[test]
    fn a_preview_is_one_short_line() {
        assert_eq!(shortened("  a\n b  "), "a b");
        let long = "word ".repeat(60);
        let shown = shortened(&long);
        assert!(shown.ends_with("word..."));
        assert!(shown.chars().count() <= 153);
    }
}

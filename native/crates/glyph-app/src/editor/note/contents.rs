use std::{sync::Arc, time::Duration};

use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement, Pixels, SharedString, Task, Window, div,
    prelude::*, px, relative,
};
use markraft_core::projection::Projection;

use super::NoteEditor;
use crate::{
    editor::present::Heading,
    theme::{ActiveTheme as _, Theme, color::fade},
    ui::FloatingSurface,
};

const LEAST_HEADINGS: usize = 2;
const NARROW: Pixels = px(860.);
const PITCH: Pixels = px(10.);
const RAIL_PADDING: Pixels = px(11.);
const MARK_WIDTH: Pixels = px(28.);
const ACTIVE_DASH: f32 = 20.;
const DASHES: [f32; 6] = [14., 11., 8., 6., 5., 4.];
const INDENTS: [f32; 6] = [0., 10., 20., 28., 34., 38.];
const PANEL_WIDTH: Pixels = px(254.);
const PANEL_RIGHT: Pixels = px(34.);
const PREVIEW_LENGTH: usize = 150;
const LEAVE_DELAY: Duration = Duration::from_millis(120);
const ACTIVE_WITHIN: Pixels = px(120.);
const ACTIVE_SHARE: f32 = 0.28;

#[derive(Default)]
pub(super) struct Contents {
    headings: Arc<[Heading]>,
    of: Option<Arc<Projection>>,
    hovered: Option<usize>,
    open: bool,
    covered: bool,
    leaving: Option<Task<()>>,
}

fn by_level(widths: [f32; 6], level: usize) -> f32 {
    widths[level.clamp(1, 6) - 1]
}

fn shortened(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match text.char_indices().nth(PREVIEW_LENGTH) {
        Some((end, _)) => format!("{}...", text[..end].trim_end()),
        None => text,
    }
}

impl NoteEditor {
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
            self.contents.headings = facts.headings().into();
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
        let limit = view.scroll_offset() + reach;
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

    fn contents_mark(
        &self,
        heading: &Heading,
        index: usize,
        active: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let hovered = self.contents.hovered;
        let grown = match hovered.map(|hovered| hovered.abs_diff(index)) {
            Some(0) => 1.35,
            Some(1) => 1.16,
            _ => 1.,
        };
        let width = match active {
            true => ACTIVE_DASH,
            false => by_level(DASHES, heading.level),
        };
        let color = match (active, hovered.is_some()) {
            (true, _) => colors.interactive_accent,
            (false, true) => fade(colors.text_tertiary, 52.),
            (false, false) => fade(colors.text_tertiary, 22.),
        };
        let heading = heading.clone();
        div()
            .id(("contents-mark", index))
            .flex()
            .items_center()
            .justify_end()
            .w(MARK_WIDTH)
            .h(PITCH)
            .cursor_pointer()
            .child(
                div()
                    .w(px(width * grown))
                    .h(px(2.))
                    .rounded(px(2.))
                    .bg(color),
            )
            .on_hover(cx.listener(move |note, inside: &bool, _, cx| {
                note.contents_hovered(inside.then_some(index), cx);
            }))
            .on_click(cx.listener(move |note, _, window, cx| {
                if active {
                    note.contents.open = !note.contents.open;
                    cx.notify();
                } else {
                    note.contents_picked(&heading, window, cx);
                }
            }))
            .into_any_element()
    }

    pub(super) fn contents(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.shows_contents(window) {
            return None;
        }
        let headings = self.headings(window, cx);
        if headings.len() < LEAST_HEADINGS {
            return None;
        }
        let active = self.active_heading(&headings, window, cx);
        let room = (window.viewport_size().height * 0.7 / PITCH) as usize;
        let first = active
            .unwrap_or_default()
            .saturating_sub(room / 2)
            .min(headings.len().saturating_sub(room));
        let marks = headings.iter().enumerate().skip(first).take(room);
        let marks: Vec<_> = marks
            .map(|(index, heading)| self.contents_mark(heading, index, active == Some(index), cx))
            .collect();
        let panel = if self.contents.open {
            Some(self.outline_panel(&headings, active, window, cx))
        } else {
            self.preview_panel(&headings, cx)
        };
        let rail = div()
            .id("contents-rail")
            .flex()
            .flex_col()
            .py(RAIL_PADDING)
            .children(marks);
        Some(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .right(px(24.))
                .flex()
                .flex_col()
                .justify_center()
                .child(rail)
                .children(panel.map(|panel| {
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .right(PANEL_RIGHT)
                        .flex()
                        .items_center()
                        .child(panel)
                }))
                .into_any_element(),
        )
    }

    fn preview_panel(&self, headings: &[Heading], cx: &mut Context<Self>) -> Option<AnyElement> {
        let index = self.contents.hovered?;
        let heading = headings.get(index)?.clone();
        let theme = cx.theme().clone();
        let title = div()
            .flex()
            .items_baseline()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(theme.scale.text.base * (13.5 / 14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(relative(1.3))
                    .line_clamp(2)
                    .child(SharedString::from(&heading.title)),
            )
            .child(level_label(heading.level, &theme));
        let text = self.preview_of(headings, index).map(|text| {
            div()
                .line_clamp(3)
                .text_size(theme.scale.text.xs)
                .line_height(relative(1.55))
                .text_color(theme.colors.text_secondary)
                .child(text)
        });
        Some(
            div()
                .id("contents-preview")
                .occlude()
                .cursor_pointer()
                .on_hover(cx.listener(move |note, inside: &bool, _, cx| {
                    note.contents_hovered(inside.then_some(index), cx);
                }))
                .on_click(cx.listener(move |note, _, window, cx| {
                    note.contents_picked(&heading, window, cx);
                }))
                .child(
                    FloatingSurface::new()
                        .w(PANEL_WIDTH)
                        .gap(px(5.))
                        .px(px(14.))
                        .py(px(12.))
                        .child(title)
                        .children(text),
                )
                .into_any_element(),
        )
    }

    fn outline_panel(
        &self,
        headings: &[Heading],
        active: Option<usize>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let colors = theme.colors;
        let rows = headings.iter().enumerate().map(|(index, heading)| {
            let active = active == Some(index);
            let picked = heading.clone();
            div()
                .id(("contents-row", index))
                .flex()
                .flex_none()
                .items_baseline()
                .gap(px(8.))
                .py(px(5.))
                .pl(px(by_level(INDENTS, heading.level)))
                .text_size(theme.scale.text.sm)
                .line_height(relative(1.35))
                .text_color(match active {
                    true => colors.text_primary,
                    false => colors.text_secondary,
                })
                .when(active, |row| row.font_weight(FontWeight::MEDIUM))
                .cursor_pointer()
                .hover(|style| style.text_color(colors.text_primary))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(SharedString::from(&heading.title)),
                )
                .child(level_label(heading.level, &theme))
                .on_click(cx.listener(move |note, _, window, cx| {
                    note.contents_picked(&picked, window, cx);
                }))
        });
        let rows: Vec<_> = rows.collect();
        div()
            .occlude()
            .on_mouse_down_out(cx.listener(|note, _, _, cx| {
                note.contents.open = false;
                cx.notify();
            }))
            .child(
                FloatingSurface::new().w(PANEL_WIDTH).child(
                    div()
                        .id("contents-outline")
                        .flex()
                        .flex_col()
                        .max_h(window.viewport_size().height * 0.6)
                        .overflow_y_scroll()
                        .px(px(12.))
                        .py(px(6.))
                        .children(rows),
                ),
            )
            .into_any_element()
    }
}

fn level_label(level: usize, theme: &Theme) -> impl IntoElement {
    div()
        .flex_none()
        .text_size(theme.scale.text.xs)
        .font_weight(FontWeight::NORMAL)
        .text_color(theme.colors.text_tertiary)
        .child(format!("H{level}"))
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

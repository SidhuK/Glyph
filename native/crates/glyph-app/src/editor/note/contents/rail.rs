use gpui::{AnyElement, Context, IntoElement as _, Pixels, Window, div, prelude::*, px};

use super::NoteEditor;
use crate::{
    editor::present::Heading,
    theme::{ActiveTheme as _, color::fade},
    ui::FocusRing as _,
};

const LEAST_HEADINGS: usize = 2;
const PITCH: Pixels = px(10.);
const RAIL_PADDING: Pixels = px(11.);
const MARK_WIDTH: Pixels = px(28.);
const ACTIVE_DASH: f32 = 20.;
const DASHES: [f32; 6] = [14., 11., 8., 6., 5., 4.];
const PANEL_RIGHT: Pixels = px(34.);

fn dash(level: usize) -> f32 {
    DASHES[level.clamp(1, 6) - 1]
}

impl NoteEditor {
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
            false => dash(heading.level),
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
                note.contents_pressed(&heading, active, window, cx);
            }))
            .into_any_element()
    }

    pub(in crate::editor::note) fn contents(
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
            .track_focus(&self.contents.focus)
            .on_key_down(cx.listener(Self::contents_key))
            .rounded(cx.theme().radius.sm)
            .inner_focus_ring(cx)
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
}

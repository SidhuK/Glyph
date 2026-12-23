use gpui::{
    AnyElement, Context, FontWeight, IntoElement, Pixels, SharedString, Window, div, prelude::*,
    px, relative,
};

use super::NoteEditor;
use crate::{
    editor::present::Heading,
    theme::{ActiveTheme as _, Theme},
    ui::FloatingSurface,
};

const INDENTS: [f32; 6] = [0., 10., 20., 28., 34., 38.];
const PANEL_WIDTH: Pixels = px(254.);

fn indent(level: usize) -> f32 {
    INDENTS[level.clamp(1, 6) - 1]
}

impl NoteEditor {
    pub(super) fn preview_panel(
        &self,
        headings: &[Heading],
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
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
                        .fades_in()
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

    pub(super) fn outline_panel(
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
                .pl(px(indent(heading.level)))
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
                FloatingSurface::new().fades_in().w(PANEL_WIDTH).child(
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

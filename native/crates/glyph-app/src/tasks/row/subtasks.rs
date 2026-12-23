use std::sync::Arc;

use glyph_core::{api::TaskRecord, tasks::identity::children_of};
use gpui::{App, Entity, IntoElement, MouseButton, Role, SharedString, div, prelude::*, px};

use crate::{
    t,
    tasks::{
        state::Tasks,
        widgets::{TaskGlyph, subtask_chip, toggle_label},
    },
    theme::ActiveTheme as _,
    ui::{FocusRing as _, HoverFill, HoverFilled as _, Named as _},
};

const ROW_HEIGHT: f32 = 26.;
const BUTTON: f32 = 22.;

fn render_subtask(
    tasks: &Entity<Tasks>,
    record: &Arc<TaskRecord>,
    cx: &App,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let colors = theme.colors;
    let title = record.display_title();
    let title: SharedString = match title.is_empty() {
        true => t!("tasks.untitled"),
        false => title.into(),
    };
    let (tasks, toggled) = (tasks.clone(), record.clone());
    div()
        .id(record.start)
        .flex()
        .min_h(px(ROW_HEIGHT))
        .items_center()
        .gap(px(6.))
        .text_size(theme.scale.text.sm)
        .text_color(colors.text_secondary)
        .child(
            div()
                .id("subtask-status")
                .flex()
                .flex_none()
                .size(px(BUTTON))
                .items_center()
                .justify_center()
                .rounded_full()
                .tab_index(0)
                .inner_focus_ring(cx)
                .named(Role::Button, toggle_label(record))
                .hover_fill(HoverFill::new(colors.bg_hover, px(999.)))
                .child(TaskGlyph::new(record.status_kind))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    let next = toggled.toggled_status();
                    tasks.update(cx, |tasks, cx| {
                        tasks.write_status(&toggled, next, window, cx);
                    });
                }),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .when(!record.is_open(), |title| {
                    title.text_color(colors.text_tertiary).line_through()
                })
                .child(title),
        )
        .children(subtask_chip(record, cx))
}

pub fn render_subtasks(
    tasks: &Entity<Tasks>,
    record: &Arc<TaskRecord>,
    cx: &App,
) -> Option<impl IntoElement + use<>> {
    let theme = cx.theme();
    let list = div().flex().flex_col();
    match tasks.read(cx).expanded_note_tasks()? {
        Ok(note_tasks) => {
            let children = children_of(note_tasks, record);
            let rows: Vec<_> = children
                .iter()
                .map(|child| render_subtask(tasks, child, cx))
                .collect();
            (!rows.is_empty()).then(|| list.children(rows))
        }
        Err(error) => Some(
            list.text_size(theme.scale.text.xs)
                .text_color(theme.colors.text_error)
                .child(t!("tasks.loadError", message = error)),
        ),
    }
}

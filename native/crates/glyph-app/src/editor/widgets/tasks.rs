use gpui::{
    AnyElement, App, Bounds, Hsla, IntoElement as _, MouseButton, Pixels, div, linear_color_stop,
    linear_gradient, point, prelude::*, px, size,
};
use markraft_gpui::Widget;

use super::{Frame, apply};
use crate::{
    assets::IconName,
    editor::{
        edits::set_task_status,
        present::{BlockKind, TASK_GAP, TASK_NUMBER_WIDTH, TaskMark, item_level},
    },
    theme::Theme,
    ui::Icon,
};

const BORDER: Pixels = px(1.75);
const RADIUS_RATIO: f32 = 0.3;
const CANCEL_SCALE: f32 = 0.8;

struct Look {
    border: Hsla,
    fill: Option<Hsla>,
    half: Option<Hsla>,
    icon: Option<(IconName, f32)>,
}

fn look(mark: TaskMark, theme: &Theme) -> Look {
    let colors = &theme.colors;
    let filled = |fill, icon| Look {
        border: gpui::transparent_black(),
        fill: Some(fill),
        half: None,
        icon: Some(icon),
    };
    match mark {
        TaskMark::Open => Look {
            border: colors.text_tertiary,
            fill: None,
            half: None,
            icon: None,
        },
        TaskMark::Started => Look {
            border: colors.palette_yellow,
            fill: None,
            half: Some(colors.palette_yellow),
            icon: None,
        },
        TaskMark::Done => filled(colors.interactive_accent, (IconName::TaskCheckIcon, 1.)),
        TaskMark::Cancelled => filled(
            colors.text_tertiary,
            (IconName::TaskCancelIcon, CANCEL_SCALE),
        ),
    }
}

fn checkbox(mark: TaskMark, side: Pixels, theme: &Theme) -> gpui::Div {
    let Look {
        border,
        fill,
        half,
        icon,
    } = look(mark, theme);
    let hover = theme.colors.text_secondary;
    div()
        .size(side)
        .flex()
        .items_center()
        .justify_center()
        .rounded(side * RADIUS_RATIO)
        .when_some(fill, |mark, fill| mark.bg(fill))
        .when(fill.is_none(), |box_| {
            box_.border(BORDER)
                .border_color(border)
                .when(mark == TaskMark::Open, |box_| {
                    box_.hover(move |style| style.border_color(hover))
                })
        })
        .when_some(half, |box_, ink| {
            box_.p(px(2.)).child(div().size_full().bg(linear_gradient(
                90.,
                linear_color_stop(gpui::transparent_black(), 0.5),
                linear_color_stop(ink, 0.5),
            )))
        })
        .when_some(icon, |box_, (name, scale)| {
            box_.child(
                Icon::new(name)
                    .size(side * scale)
                    .color(theme.colors.text_inverse),
            )
        })
}

pub fn checkboxes(frame: &Frame<'_>, cx: &App) -> Vec<Widget> {
    let theme = &frame.facts.theme;
    let side = frame.facts.metrics.size;
    let editable = !frame.view.read(cx).read_only();
    let mut widgets = Vec::new();
    for line in frame.lines {
        let Some((depth, item)) = frame.facts.flow(line.index).and_then(item_level) else {
            continue;
        };
        let BlockKind::Task(mark) = item.kind else {
            continue;
        };
        let Some(before) = frame.facts.item_before(line.index) else {
            continue;
        };
        let numbered = frame
            .facts
            .flow(line.index)
            .is_some_and(|flow| depth > 0 && flow.levels[depth - 1].kind == BlockKind::Numbers);
        let shift = if numbered {
            item.size * (TASK_NUMBER_WIDTH + TASK_GAP)
        } else {
            px(0.)
        };
        let origin = point(
            frame.column.left() + item.left + shift,
            line.first_row + (line.line_height - side) / 2.,
        );
        widgets.push(Widget {
            bounds: Bounds::new(origin, size(side, side)),
            element: element(frame, mark, before, side, theme, editable),
        });
    }
    widgets
}

fn element(
    frame: &Frame<'_>,
    mark: TaskMark,
    before: usize,
    side: Pixels,
    theme: &Theme,
    editable: bool,
) -> AnyElement {
    let view = frame.view.clone();
    let next = if mark == TaskMark::Done { ' ' } else { 'x' };
    let task = checkbox(mark, side, theme).id(("task", before)).occlude();
    if !editable {
        return task.into_any_element();
    }
    task.cursor_pointer()
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .on_click(move |_, _, cx| {
            apply(&view, cx, |view| {
                set_task_status(view.state(), before, next)
            });
        })
        .into_any_element()
}

use std::time::Duration;

use gpui::{
    AnyElement, App, Bounds, ElementId, Hsla, IntoElement as _, MouseButton, Pixels, Window, div,
    point, prelude::*, px, relative, size,
};
use markraft_gpui::Widget;

use super::{Frame, apply};
use crate::{
    assets::IconName,
    editor::{
        edits::set_task_status,
        present::{BlockKind, TASK_GAP, TASK_NUMBER_WIDTH, TaskMark, item_level},
    },
    theme::{Theme, motion::Curve},
    ui::{Icon, animate, animate_late},
};

const BORDER: Pixels = px(1.75);
const RADIUS_RATIO: f32 = 0.3;
const FILL: Duration = Duration::from_millis(120);
const DRAW: Duration = Duration::from_millis(180);
const DRAW_DELAY: Duration = Duration::from_millis(40);
const WIPE: Duration = Duration::from_millis(140);

#[derive(Clone, Copy)]
struct Mark {
    icon: IconName,
    scale: f32,
    stroke: f32,
}

const CHECK: Mark = Mark {
    icon: IconName::TaskCheckIcon,
    scale: 1.,
    stroke: 2.75,
};
const CANCEL: Mark = Mark {
    icon: IconName::TaskCancelIcon,
    scale: 0.8,
    stroke: 2.5,
};

struct Look {
    border: Hsla,
    fill: Option<Hsla>,
    half: Option<Hsla>,
    icon: Mark,
}

struct Shown {
    filled: f32,
    drawn: f32,
}

impl Shown {
    const fn settled(is_filled: bool) -> Self {
        let share = if is_filled { 1. } else { 0. };
        Self {
            filled: share,
            drawn: share,
        }
    }

    fn follow(before: usize, is_filled: bool, window: &mut Window, cx: &mut App) -> Self {
        let target = Self::settled(is_filled);
        let (fill, draw, delay) = match is_filled {
            true => ((FILL, Curve::Linear), (DRAW, Curve::EaseOut), DRAW_DELAY),
            false => ((WIPE, Curve::Ease), (WIPE, Curve::EaseIn), Duration::ZERO),
        };
        let filled = animate(
            ElementId::from(("task-fill", before)),
            target.filled,
            fill,
            window,
            cx,
        );
        let mark = ElementId::from(("task-mark", before));
        Self {
            filled,
            drawn: animate_late(mark, target.drawn, draw, delay, window, cx),
        }
    }
}

fn look(mark: TaskMark, theme: &Theme) -> Look {
    let colors = &theme.colors;
    let open = Look {
        border: colors.text_tertiary,
        fill: None,
        half: None,
        icon: CHECK,
    };
    match mark {
        TaskMark::Open => open,
        TaskMark::Started => Look {
            border: colors.palette_yellow,
            half: Some(colors.palette_yellow),
            ..open
        },
        TaskMark::Done => Look {
            fill: Some(colors.interactive_accent),
            ..open
        },
        TaskMark::Cancelled => Look {
            fill: Some(colors.text_tertiary),
            icon: CANCEL,
            ..open
        },
    }
}

fn checkbox(
    mark: TaskMark,
    side: Pixels,
    radius: Pixels,
    shown: &Shown,
    theme: &Theme,
) -> gpui::Div {
    let look = look(mark, theme);
    let hover = theme.colors.text_secondary;
    let fill = look.fill.unwrap_or(theme.colors.interactive_accent);
    let layer = || div().absolute().inset_0().rounded(radius);
    let outline = layer()
        .border(BORDER)
        .border_color(look.border)
        .opacity(1. - shown.filled)
        .when(mark == TaskMark::Open, |outline| {
            outline.hover(move |style| style.border_color(hover))
        })
        .when_some(look.half, |outline, ink| {
            outline
                .flex()
                .p(px(2.))
                .justify_end()
                .child(div().h_full().w(relative(0.5)).bg(ink))
        });
    let icon = Icon::new(look.icon.icon)
        .size(side * look.icon.scale)
        .stroke(look.icon.stroke)
        .color(theme.colors.text_inverse);
    let icon = div()
        .flex()
        .size(side)
        .items_center()
        .justify_center()
        .child(icon);
    div()
        .relative()
        .size(side)
        .rounded(radius)
        .when(shown.filled < 1., |box_| box_.child(outline))
        .when(shown.filled > 0., |box_| {
            box_.child(layer().bg(fill).opacity(shown.filled))
        })
        .when(shown.drawn > 0., |box_| {
            box_.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .h_full()
                    .w(side * shown.drawn)
                    .overflow_hidden()
                    .child(icon),
            )
        })
}

pub fn status_mark(mark: TaskMark, side: Pixels, theme: &Theme) -> gpui::Div {
    let shown = Shown::settled(look(mark, theme).fill.is_some());
    checkbox(mark, side, side / 2., &shown, theme)
}

pub fn checkboxes(frame: &Frame<'_>, window: &mut Window, cx: &mut App) -> Vec<Widget> {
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
        let is_filled = matches!(mark, TaskMark::Done | TaskMark::Cancelled);
        let shown = Shown::follow(before, is_filled, window, cx);
        let box_ = checkbox(mark, side, side * RADIUS_RATIO, &shown, theme);
        widgets.push(Widget {
            bounds: Bounds::new(origin, size(side, side)),
            element: element(frame, box_, mark, before, editable),
        });
    }
    widgets
}

fn element(
    frame: &Frame<'_>,
    box_: gpui::Div,
    mark: TaskMark,
    before: usize,
    editable: bool,
) -> AnyElement {
    let (view, note) = (frame.view.clone(), frame.note.clone());
    let closes = mark != TaskMark::Done;
    let next = if closes { 'x' } else { ' ' };
    let task = box_.id(("task", before)).block_mouse_except_scroll();
    if !editable {
        return task.into_any_element();
    }
    task.cursor_pointer()
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .on_click(move |_, window, cx| {
            note.update(cx, |note, cx| note.ink_task(before, closes, window, cx));
            apply(&view, cx, |view| {
                set_task_status(view.state(), before, next)
            });
        })
        .into_any_element()
}

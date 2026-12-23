use std::sync::Arc;

use glyph_core::api::{TaskRecord, TaskStatusKind};
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, Entity, Hsla, IntoElement, MouseButton,
    MouseDownEvent, PathBuilder, Pixels, RenderOnce, Role, SharedString, Window, canvas, div,
    point, prelude::*, px,
};

use super::status_menu;
use crate::{
    t,
    tasks::{row::shown_title, state::Tasks},
    theme::ActiveTheme as _,
    ui::{FocusRing as _, Hinted as _, HoverFill, HoverFilled as _, Named as _, show_context_menu},
};

const VIEW_BOX: f32 = 16.;
const RING_STROKE: f32 = 1.5;
const RING_RADIUS: f32 = 6.75;
const MARK_STROKE: f32 = 1.7;
const DISC: f32 = 15.;
const BUTTON: f32 = 22.;
const FILL: std::time::Duration = std::time::Duration::from_millis(180);
const TICK: [(f32, f32); 3] = [(4.9, 8.2), (7., 10.3), (11.1, 5.9)];
const CROSS: [[(f32, f32); 2]; 2] = [
    [(5.75, 5.75), (10.25, 10.25)],
    [(10.25, 5.75), (5.75, 10.25)],
];

type Place = dyn Fn(f32, f32) -> gpui::Point<Pixels>;

fn paint(path: PathBuilder, color: Hsla, window: &mut Window) {
    match path.build() {
        Ok(path) => window.paint_path(path, color),
        Err(error) => tracing::warn!(%error, "a task mark could not be drawn"),
    }
}

fn paint_line(points: &[(f32, f32)], unit: Pixels, at: &Place, color: Hsla, window: &mut Window) {
    let mut path = PathBuilder::stroke(unit * MARK_STROKE);
    for (index, (x, y)) in points.iter().enumerate() {
        match index {
            0 => path.move_to(at(*x, *y)),
            _ => path.line_to(at(*x, *y)),
        }
    }
    paint(path, color, window);
}

fn paint_ring(unit: Pixels, at: &Place, color: Hsla, window: &mut Window) {
    let radius = point(unit * RING_RADIUS, unit * RING_RADIUS);
    let (top, bottom) = (8. - RING_RADIUS, 8. + RING_RADIUS);
    let mut path = PathBuilder::stroke(unit * RING_STROKE);
    path.move_to(at(8., top));
    path.arc_to(radius, px(0.), false, true, at(8., bottom));
    path.arc_to(radius, px(0.), false, true, at(8., top));
    path.close();
    paint(path, color, window);
}

fn paint_pie(unit: Pixels, at: &Place, color: Hsla, window: &mut Window) {
    let radius = point(unit * 4.25, unit * 4.25);
    let mut path = PathBuilder::fill();
    path.move_to(at(8., 8.));
    path.line_to(at(8., 3.75));
    path.arc_to(radius, px(0.), false, true, at(8., 12.25));
    path.close();
    paint(path, color, window);
}

fn drawn_part(tick: &[(f32, f32); 3], share: f32) -> Vec<(f32, f32)> {
    let length = |from: (f32, f32), to: (f32, f32)| (to.0 - from.0).hypot(to.1 - from.1);
    let legs = [length(tick[0], tick[1]), length(tick[1], tick[2])];
    let mut left = (legs[0] + legs[1]) * share.clamp(0., 1.);
    let mut points = vec![tick[0]];
    for (index, leg) in legs.into_iter().enumerate() {
        let part = (left / leg).min(1.);
        if part <= 0. {
            break;
        }
        let (from, to) = (tick[index], tick[index + 1]);
        points.push((
            from.0 + (to.0 - from.0) * part,
            from.1 + (to.1 - from.1) * part,
        ));
        left -= leg;
    }
    points
}

#[derive(IntoElement, Clone, Copy)]
pub struct TaskGlyph {
    status: TaskStatusKind,
    size: f32,
    fill: f32,
}

impl TaskGlyph {
    pub fn new(status: TaskStatusKind) -> Self {
        Self {
            status,
            size: VIEW_BOX,
            fill: 1.,
        }
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn filled(mut self, fill: f32) -> Self {
        self.fill = fill;
        self
    }
}

impl RenderOnce for TaskGlyph {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let status = self.status;
        let unit = px(self.size / VIEW_BOX);
        let (ring, disc) = match status {
            TaskStatusKind::Todo => (Some(colors.text_tertiary), None),
            TaskStatusKind::InProgress => (Some(colors.palette_yellow), None),
            TaskStatusKind::Done => (None, Some(colors.interactive_accent)),
            TaskStatusKind::Cancelled => (None, Some(colors.text_quaternary)),
        };
        let grown = 0.45 + 0.55 * (self.fill * 1.5).min(1.);
        let mark = ((self.fill - 0.2) / 0.8).max(0.);
        let circle = move |size: f32| {
            div()
                .absolute()
                .top(unit * ((VIEW_BOX - size) / 2.))
                .left(unit * ((VIEW_BOX - size) / 2.))
                .size(unit * size)
                .rounded_full()
        };
        div()
            .relative()
            .flex_none()
            .size(px(self.size))
            .children(disc.map(|disc| circle(DISC * grown).bg(disc)))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds: Bounds<Pixels>, _, window, _| {
                        let origin = bounds.origin;
                        let at = move |x: f32, y: f32| origin + point(unit * x, unit * y);
                        let ink = colors.bg_primary;
                        if let Some(ring) = ring {
                            paint_ring(unit, &at, ring, window);
                        }
                        match status {
                            TaskStatusKind::Todo => {}
                            TaskStatusKind::InProgress => {
                                paint_pie(unit, &at, colors.palette_yellow, window);
                            }
                            TaskStatusKind::Done => {
                                paint_line(&drawn_part(&TICK, mark), unit, &at, ink, window);
                            }
                            TaskStatusKind::Cancelled => {
                                for line in &CROSS {
                                    paint_line(line, unit, &at, ink, window);
                                }
                            }
                        }
                    },
                )
                .absolute()
                .inset_0(),
            )
    }
}

pub fn toggle_label(record: &TaskRecord) -> SharedString {
    let task = shown_title(record);
    match record.status_kind.is_open() {
        true => t!("tasks.markDone", task = task),
        false => t!("tasks.reopen", task = task),
    }
}

pub fn status_circle(
    tasks: &Entity<Tasks>,
    record: &Arc<TaskRecord>,
    shown: TaskStatusKind,
    is_filling: bool,
    cx: &App,
) -> AnyElement {
    let (toggled, opened) = (tasks.clone(), tasks.clone());
    let (record_toggled, record_opened) = (record.clone(), record.clone());
    let selector = format!("task-status-{}", record.start);
    let glyph = match is_filling && !shown.is_open() {
        true => TaskGlyph::new(shown)
            .with_animation("fill", Animation::new(FILL), |glyph, progress| {
                glyph.filled(progress)
            })
            .into_any_element(),
        false => TaskGlyph::new(shown).into_any_element(),
    };
    let hover = cx.theme().colors.bg_hover;
    let name = toggle_label(record);
    div()
        .id("task-status")
        .debug_selector(move || selector)
        .flex()
        .flex_none()
        .size(px(BUTTON))
        .items_center()
        .justify_center()
        .rounded_full()
        .tab_index(0)
        .inner_focus_ring(cx)
        .hover_fill(HoverFill::new(hover, px(999.)))
        .child(glyph)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            toggled.update(cx, |tasks, cx| tasks.toggle(&record_toggled, window, cx));
        })
        .on_mouse_down(
            MouseButton::Right,
            move |event: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                let (tasks, record) = (opened.clone(), record_opened.clone());
                let menu = status_menu(record.status_kind, move |status, window, cx| {
                    tasks.update(cx, |tasks, cx| {
                        tasks.set_status(&record, status, window, cx);
                    });
                });
                show_context_menu(menu, event.position, window, cx);
            },
        )
        .hinted(t!("tasks.statusHint"))
        .named(Role::Button, name)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tick_grows_from_its_start() {
        assert_eq!(drawn_part(&TICK, 0.), vec![TICK[0]]);
        assert_eq!(drawn_part(&TICK, 1.).len(), 3);
        let half = drawn_part(&TICK, 0.2);
        assert_eq!(half.len(), 2);
        assert!(half[1].0 > TICK[0].0 && half[1].0 < TICK[1].0);
    }
}

use std::sync::Arc;

use glyph_core::{
    api::TaskRecord,
    tasks::{identity::TaskKey, priority::PriorityLevel},
};
use gpui::{
    App, Context, DragMoveEvent, ElementId, Entity, IntoElement, Pixels, Point, Render, Window,
    div, prelude::*, px,
};

use super::{
    pane::TasksPane,
    row::{ROW_HEIGHT, shown_title},
    widgets::{TaskGlyph, date_chip, note_chip, priority_glyph},
};
use crate::{
    theme::{ActiveTheme as _, ring},
    ui::{carry, edge_step},
};

pub const DRAGGED_OPACITY: f32 = 0.5;
const ROW_WIDTH: f32 = 360.;

#[derive(Clone)]
pub struct DraggedTask {
    pub record: Arc<TaskRecord>,
    card_width: Option<Pixels>,
}

impl DraggedTask {
    pub fn row(record: &Arc<TaskRecord>) -> Self {
        Self {
            record: record.clone(),
            card_width: None,
        }
    }

    pub fn card(record: &Arc<TaskRecord>, width: Pixels) -> Self {
        Self {
            record: record.clone(),
            card_width: Some(width),
        }
    }
}

pub struct TaskGhost(DraggedTask);

impl Render for TaskGhost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let DraggedTask { record, card_width } = &self.0;
        let today = crate::app::day(cx).read(cx).today();
        let theme = cx.theme();
        let mut shadow = theme.floating_shadow();
        shadow.push(ring(1., theme.colors.border_default));
        let ghost = div()
            .flex()
            .bg(theme.colors.bg_primary)
            .shadow(shadow)
            .font_family(theme.fonts.ui.clone())
            .text_color(theme.colors.text_primary);
        let glyph = TaskGlyph::new(record.status_kind);
        let title = shown_title(record);
        let has_priority = PriorityLevel::of(record.priority) != PriorityLevel::None;
        let priority = has_priority.then(|| priority_glyph(record.priority, cx));
        let due = record.due.as_deref().map(|due| date_chip(due, today, cx));
        match card_width {
            None => ghost
                .w(px(ROW_WIDTH))
                .h(px(ROW_HEIGHT))
                .items_center()
                .gap(px(6.))
                .px(px(10.))
                .rounded(theme.radius.md)
                .text_size(theme.scale.text.base)
                .child(glyph)
                .child(div().min_w_0().truncate().child(title)),
            Some(width) => ghost
                .w(*width)
                .flex_col()
                .gap(px(6.))
                .px(px(10.))
                .py(px(8.))
                .rounded(theme.radius.r8)
                .text_size(theme.scale.text.sm)
                .child(
                    div()
                        .flex()
                        .gap(px(6.))
                        .child(glyph)
                        .child(div().flex_1().min_w_0().child(title)),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(6.))
                        .pl(px(22.))
                        .children(priority)
                        .children(due)
                        .child(note_chip(record, true, cx)),
                ),
        }
    }
}

#[derive(Default)]
pub struct DragState {
    held: Option<TaskKey>,
    step: Pixels,
    is_running: bool,
}

impl TasksPane {
    pub fn start_drag(
        &mut self,
        dragged: &DraggedTask,
        (key, grip): (ElementId, Point<Pixels>),
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Entity<TaskGhost> {
        self.drag_mut().held = Some(dragged.record.key());
        self.board_mut().aim_at(None);
        cx.notify();
        carry(key, TaskGhost(dragged.clone()), grip, window, cx)
    }

    pub fn is_dragged(&self, record: &TaskRecord, cx: &App) -> bool {
        let held = self.drag().held.as_ref().filter(|_| cx.has_active_drag());
        held.is_some_and(|held| *held == record.key())
    }

    pub fn drag_over(
        &mut self,
        event: &DragMoveEvent<DraggedTask>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let step = edge_step(event.event.position, event.bounds).y;
        self.drag_mut().step = step;
        if step != px(0.) && !self.drag().is_running {
            self.drag_mut().is_running = true;
            self.scroll_drag(window, cx);
        }
    }

    fn scroll_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let step = self.drag().step;
        if !cx.has_active_drag() || step == px(0.) {
            self.drag_mut().step = px(0.);
            self.drag_mut().is_running = false;
            return;
        }
        self.list().scroll_by(-step);
        cx.notify();
        cx.on_next_frame(window, |pane, window, cx| pane.scroll_drag(window, cx));
    }
}

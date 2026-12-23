use std::sync::Arc;

use gpui::{
    App, Context, DragMoveEvent, IntoElement, Pixels, Point, Render, SharedString, Window, div,
    prelude::*, px,
};

use super::{ROW_HEIGHT, Table};
use crate::{
    databases::state::RowMove,
    theme::{ActiveTheme as _, color::fade, ring},
    ui::{edge_step, landed, scrolled_by},
};

const GHOST_WIDTH: f32 = 420.;

#[derive(Clone, Debug)]
pub struct DraggedRow {
    pub path: SharedString,
    pub title: SharedString,
    pub group: SharedString,
}

pub struct RowGhost {
    title: SharedString,
}

impl DraggedRow {
    pub fn ghost(&self) -> RowGhost {
        RowGhost {
            title: self.title.clone(),
        }
    }
}

impl Render for RowGhost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let mut shadow = theme.floating_shadow();
        shadow.push(ring(1., fade(colors.interactive_accent, 30.)));
        div()
            .flex()
            .w(px(GHOST_WIDTH))
            .h(px(ROW_HEIGHT))
            .items_center()
            .px(px(16.))
            .bg(colors.bg_primary)
            .shadow(shadow)
            .font_family(theme.fonts.ui.clone())
            .text_size(theme.scale.text.sm)
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(colors.text_primary)
            .child(div().min_w_0().truncate().child(self.title.clone()))
    }
}

#[derive(Default)]
pub struct DragState {
    held: Option<DraggedRow>,
    step: Point<Pixels>,
    is_running: bool,
}

impl Table {
    pub(super) fn hold(&mut self, dragged: DraggedRow) {
        self.drag.held = Some(dragged);
    }

    pub(super) fn is_dragged(&self, path: &str, group: Option<&SharedString>, cx: &App) -> bool {
        let held = self.drag.held.as_ref().filter(|_| cx.has_active_drag());
        held.is_some_and(|held| held.path == path && Some(&held.group) == group)
    }

    pub(super) fn drag_over(
        &mut self,
        event: &DragMoveEvent<DraggedRow>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.drag.step = edge_step(event.event.position, event.bounds);
        self.drag.step.x = px(0.);
        if self.drag.step != Point::default() && !self.drag.is_running {
            self.drag.is_running = true;
            self.scroll_drag(window, cx);
        }
    }

    fn scroll_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !cx.has_active_drag() || self.drag.step == Point::default() {
            self.drag.step = Point::default();
            self.drag.is_running = false;
            return;
        }
        let handle = self.rows.0.borrow().base_handle.clone();
        handle.set_offset(scrolled_by(
            handle.offset(),
            self.drag.step,
            handle.max_offset(),
        ));
        cx.notify();
        cx.on_next_frame(window, |table, window, cx| table.scroll_drag(window, cx));
    }

    pub(super) fn drop_row(
        &mut self,
        dragged: &DraggedRow,
        group: SharedString,
        before: Option<SharedString>,
        cx: &mut Context<Self>,
    ) {
        let Some(shown) = &self.shown else {
            return;
        };
        if group == dragged.group && before.as_ref() == Some(&dragged.path) {
            return;
        }
        landed(cx);
        let request = RowMove {
            path: dragged.path.clone(),
            source: dragged.group.clone(),
            target: group,
            before,
            loaded: Arc::clone(&shown.items.loaded),
            leads: true,
        };
        self.collections
            .update(cx, |collections, cx| collections.move_row(request, cx));
    }
}

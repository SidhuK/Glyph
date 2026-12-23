use gpui::{
    AnyElement, Context, IntoElement, Pixels, Render, Window, div, linear_color_stop,
    linear_gradient, list, prelude::*, px,
};

use super::{PaneItem, TasksPane};
use crate::{
    activity::{bottom_room, content_width},
    t,
    tasks::{drag::DraggedTask, state::NEW_TASK},
    theme::{ActiveTheme as _, color::fade},
    ui::{Pressable, followed_focus, measured, show_item},
};

const LOADING_HEIGHT: f32 = 120.;
const FADE: f32 = 12.;

impl TasksPane {
    fn content_width(&self, window: &Window) -> Pixels {
        content_width(self.viewport.width, window.viewport_size().width)
    }

    fn render_status(&self, cx: &Context<Self>) -> AnyElement {
        let tasks = self.tasks.read(cx);
        let Some(error) = tasks.error() else {
            return div().h(px(LOADING_HEIGHT)).into_any_element();
        };
        let retried = self.tasks.clone();
        let theme = cx.theme();
        let retry = Pressable::new("retry-tasks")
            .selector("retry-tasks")
            .disabled(tasks.is_loading())
            .h(px(22.))
            .px(px(6.))
            .text_size(theme.scale.text.xs)
            .text_color(theme.colors.text_tertiary)
            .hover_fill(theme.colors.bg_hover)
            .hover_ink(theme.colors.text_primary)
            .text(t!("tasks.retry"))
            .on_click(move |_, _, cx| retried.update(cx, |tasks, cx| tasks.reload(cx)));
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(theme.scale.text.sm)
            .text_color(theme.colors.text_secondary)
            .child(t!("tasks.loadError", message = error.clone()))
            .child(retry)
            .into_any_element()
    }

    fn render_item(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(item) = self.items.get(index).copied() else {
            return div().into_any_element();
        };
        let width = self.content_width(window);
        let content = match item {
            PaneItem::Header => self.render_header(cx).into_any_element(),
            PaneItem::NewTask => div()
                .pb(px(16.))
                .child(self.quick_add_at(&NEW_TASK.into(), None, window, cx))
                .into_any_element(),
            PaneItem::Toolbar => self.render_toolbar(window, cx).into_any_element(),
            PaneItem::WeekStrip => div()
                .pb(px(16.))
                .child(self.render_week_strip(cx))
                .into_any_element(),
            PaneItem::Status => self.render_status(cx),
            PaneItem::Board => self.render_board(width, window, cx),
            PaneItem::Row(row) => self.render_row(row, window, cx),
            PaneItem::End => div()
                .h(bottom_room(window.viewport_size().width))
                .into_any_element(),
        };
        let within = followed_focus(("task-item", index), window, cx, move |pane, _, cx| {
            if pane.items.get(index) != Some(&PaneItem::Board) {
                show_item(&pane.list, index);
                cx.notify();
            }
        });
        div()
            .track_focus(&within)
            .flex()
            .w_full()
            .justify_center()
            .child(div().w(width).child(content))
            .into_any_element()
    }

    fn render_sticky_week(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        (self.scrolled_past(PaneItem::WeekStrip) > px(0.)).then(|| {
            div()
                .absolute()
                .top_0()
                .left_0()
                .w_full()
                .flex()
                .justify_center()
                .child(
                    div()
                        .w(self.content_width(window))
                        .occlude()
                        .child(self.render_week_strip(cx)),
                )
                .into_any_element()
        })
    }
}

impl Render for TasksPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.drop_closed_forms(window, cx);
        self.sync_items(cx);
        self.scrolled = self.list.logical_scroll_top();
        let rows = list(self.list.clone(), cx.processor(Self::render_item));
        let sticky = self.render_sticky_week(window, cx);
        let undo = self.render_undo(window, cx);
        let background = cx.theme().colors.bg_primary;
        let fade = linear_gradient(
            0.,
            linear_color_stop(background, 0.),
            linear_color_stop(fade(background, 0.), 1.),
        );
        div()
            .id("tasks")
            .debug_selector(|| "tasks".into())
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(background)
            .child(measured(
                self.viewport,
                |pane: &mut Self, size| pane.viewport = size,
                cx,
            ))
            .on_drag_move::<DraggedTask>(cx.listener(Self::drag_over))
            .capture_any_mouse_down(cx.listener(Self::press))
            .capture_any_mouse_up(cx.listener(Self::release))
            .when(self.viewport.width > px(0.), |pane| {
                pane.child(rows.size_full())
            })
            .children(sticky)
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .w_full()
                    .h(px(FADE))
                    .bg(fade),
            )
            .children(undo)
    }
}

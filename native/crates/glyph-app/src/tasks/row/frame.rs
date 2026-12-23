use glyph_core::{
    api::{TaskFieldKey, TaskRecord},
    tasks::{held::COMPLETION_COLLAPSE, views::TaskItem},
};
use gpui::{
    AnyElement, App, Context, ElementId, FontWeight, IntoElement, Role, SharedString, Window, div,
    prelude::*, px,
};

use super::expanded::render_expanded;
use crate::{
    t,
    tasks::{
        drag::{DRAGGED_OPACITY, DraggedTask},
        pane::TasksPane,
        widgets::{
            date_chip, invalid_date_chip, note_chip, priority_glyph, status_circle, subtask_chip,
        },
    },
    theme::{ActiveTheme as _, color::fade, motion::Curve, ring},
    ui::{
        FocusRing as _, HairlineTags, Homes as _, HoverFill, HoverFilled as _, Named as _, animate,
    },
};

pub const ROW_HEIGHT: f32 = 30.;
const INDENT: f32 = 22.;
const TAG_LIMIT: usize = 3;

pub fn shown_title(record: &TaskRecord) -> SharedString {
    let title = record.display_title();
    match title.is_empty() {
        true => t!("tasks.untitled"),
        false => title.into(),
    }
}

fn row_title(item: &TaskItem, is_closed: bool, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let colors = theme.colors;
    let record = &item.record;
    let tags = (!record.tags.is_empty())
        .then(|| HairlineTags::first(&record.tags, TAG_LIMIT).flex_shrink_1());
    let subtasks = (!item.subtasks_inline)
        .then(|| subtask_chip(record, cx))
        .flatten();
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .min_w_0()
                .truncate()
                .when(is_closed, |title| {
                    title.text_color(colors.text_tertiary).line_through()
                })
                .child(shown_title(record)),
        )
        .children(tags)
        .children(subtasks)
}

impl TasksPane {
    fn render_row_main(
        &self,
        item: &TaskItem,
        is_closed: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let record = &item.record;
        let today = self.tasks().read(cx).today();
        let due = record.due.as_deref().filter(|_| item.show_date);
        let returns_focus = self.returns_focus_to(&item.id);
        let id = item.id.clone();
        let selector = format!("task-{}", record.start);
        div()
            .id("task-main")
            .debug_selector(move || selector)
            .flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .items_center()
            .gap(px(8.))
            .rounded(theme.radius.md)
            .text_size(theme.scale.text.base)
            .font_weight(FontWeight::NORMAL)
            .text_color(theme.colors.text_primary)
            .when(returns_focus, |main| main.track_focus(self.row_focus()))
            .tab_index(0)
            .inner_focus_ring(cx)
            .named(Role::Button, shown_title(record))
            .child(row_title(item, is_closed, cx))
            .children(
                record
                    .invalid
                    .contains(&TaskFieldKey::Due)
                    .then(|| invalid_date_chip(cx)),
            )
            .children(due.map(|due| date_chip(due, today, cx)))
            .children(item.show_note.then(|| note_chip(record, false, cx)))
            .on_click(cx.listener(move |pane, _, window, cx| pane.expand(&id, window, cx)))
            .into_any_element()
    }

    pub(in crate::tasks) fn render_task(
        &mut self,
        item: &TaskItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tasks = self.tasks().clone();
        let state = tasks.read(cx);
        let record = item.record.clone();
        let held = state.held().get(&record.key());
        let shown = held.map_or(record.status_kind, |held| held.next_status);
        let is_held = held.is_some();
        let is_leaving = held.is_some_and(|held| held.is_leaving) && !state.includes_done();
        let is_dragged = self.is_dragged(&record, cx);
        let is_expanded = state.is_expanded(&item.id);
        let can_drag = self.can_drag(cx) && !is_expanded;
        let share = animate(
            format!("leaving-{}", item.id),
            match is_leaving {
                true => 0.,
                false => 1.,
            },
            (COMPLETION_COLLAPSE, Curve::Ease),
            window,
            cx,
        );
        let main = match self.title_editor(&item.id, &record, window, cx) {
            Some(editor) => editor.into_any_element(),
            None => self.render_row_main(item, !shown.is_open(), cx),
        };
        let pane = cx.entity();
        let theme = cx.theme();
        let colors = theme.colors;
        let radius = theme.radius.md;
        let accent = fade(colors.interactive_accent, 22.);
        let row = div()
            .id("task-row")
            .flex()
            .h(px(ROW_HEIGHT))
            .items_center()
            .gap(px(6.))
            .pl(px(2.))
            .pr(px(6.))
            .rounded(radius)
            .when(!is_expanded, |row| {
                row.hover_fill(HoverFill::new(colors.bg_hover, radius))
            })
            .child(
                div()
                    .flex()
                    .flex_none()
                    .w(px(16.))
                    .justify_center()
                    .child(priority_glyph(record.priority, cx)),
            )
            .child(status_circle(&tasks, &record, shown, is_held, cx))
            .child(main);
        let panel = is_expanded.then(|| render_expanded(&tasks, &record, false, cx));
        let body = div()
            .ml(px(INDENT * item.depth as f32))
            .rounded(radius)
            .when(is_expanded, |body| {
                body.my(px(4.))
                    .bg(colors.state_selected)
                    .shadow(vec![ring(1., accent).inset()])
                    .child(self.track_expanded(cx))
            })
            .relative()
            .child(row)
            .children(panel);
        let key = ElementId::from(SharedString::from(item.id.clone()));
        div()
            .id(key.clone())
            .relative()
            .when(share < 1., |frame| {
                frame
                    .h(px(ROW_HEIGHT * share))
                    .opacity(share)
                    .overflow_hidden()
            })
            .homes(&key, is_dragged, DRAGGED_OPACITY, cx)
            .when(can_drag, |frame| {
                let dragged = DraggedTask::row(&record);
                frame.on_drag(dragged, move |dragged, grip, window, cx| {
                    let from = (key.clone(), grip);
                    pane.update(cx, |pane, cx| pane.start_drag(dragged, from, window, cx))
                })
            })
            .child(body)
            .into_any_element()
    }
}

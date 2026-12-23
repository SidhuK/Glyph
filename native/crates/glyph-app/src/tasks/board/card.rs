use std::sync::Arc;

use glyph_core::{api::TaskRecord, tasks::priority::PriorityLevel};
use gpui::{
    AnyElement, App, Context, ElementId, IntoElement, Role, SharedString, Window, canvas, div,
    prelude::*, px,
};

use super::CARD_GAP;
use crate::{
    tasks::{
        drag::{DRAGGED_OPACITY, DraggedTask},
        pane::TasksPane,
        row::{render_expanded, shown_title},
        state::card_id,
        widgets::{
            date_chip, note_chip, priority_glyph, priority_label, status_circle, subtask_chip,
        },
    },
    theme::{
        ActiveTheme as _,
        color::{fade, mix},
        ring,
    },
    ui::{FocusRing as _, HairlineTags, Hinted as _, Homes as _, Named as _},
};

const TAG_LIMIT: usize = 2;

fn card_meta(record: &TaskRecord, today: chrono::NaiveDate, cx: &App) -> impl IntoElement + use<> {
    let has_priority = PriorityLevel::of(record.priority) != PriorityLevel::None;
    let priority = has_priority.then(|| {
        div()
            .id("priority")
            .relative()
            .child(priority_glyph(record.priority, cx))
            .hinted(priority_label(record.priority))
    });
    let due = record.due.as_deref().map(|due| date_chip(due, today, cx));
    let tags = (!record.tags.is_empty()).then(|| HairlineTags::first(&record.tags, TAG_LIMIT));
    div()
        .flex()
        .flex_wrap()
        .min_w_0()
        .items_center()
        .gap(px(6.))
        .pl(px(22.))
        .children(priority)
        .children(due)
        .children(subtask_chip(record, cx))
        .children(tags)
        .child(note_chip(record, true, cx))
}

impl TasksPane {
    fn render_card_title(
        &self,
        record: &Arc<TaskRecord>,
        id: &SharedString,
        is_closed: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        let text = theme.scale.text.sm;
        let returns_focus = self.returns_focus_to(id);
        let selector = format!("card-title-{}", record.start);
        let id = id.clone();
        div()
            .id("card-title")
            .debug_selector(move || selector)
            .flex_1()
            .min_w_0()
            .text_size(text)
            .line_height(theme.scale.leading(text, 1.4))
            .text_color(colors.text_primary)
            .when(is_closed, |title| {
                title.text_color(colors.text_tertiary).line_through()
            })
            .when(returns_focus, |title| title.track_focus(self.row_focus()))
            .tab_index(0)
            .inner_focus_ring(cx)
            .named(Role::Button, shown_title(record))
            .child(shown_title(record))
            .on_click(cx.listener(move |pane, _, window, cx| pane.expand(&id, window, cx)))
    }

    pub(super) fn render_card(
        &mut self,
        record: &Arc<TaskRecord>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tasks = self.tasks().clone();
        let state = tasks.read(cx);
        let today = state.today();
        let key = record.key();
        let held = state.held().get(&key);
        let shown = held.map_or(record.status_kind, |held| held.next_status);
        let is_held = held.is_some();
        let id = card_id(record);
        let is_expanded = state.is_expanded(&id);
        let is_dragged = self.is_dragged(record, cx);
        let known = self.board().height_of(record);
        let title = match self.title_editor(&id, record, window, cx) {
            Some(editor) => editor.into_any_element(),
            None => self
                .render_card_title(record, &id, !shown.is_open(), cx)
                .into_any_element(),
        };
        let details = match is_expanded {
            true => render_expanded(&tasks, record, true, cx).into_any_element(),
            false => card_meta(record, today, cx).into_any_element(),
        };
        let circle = status_circle(&tasks, record, shown, is_held, cx);
        let pane = cx.entity();
        let measure = canvas(
            move |bounds, window, cx| {
                if bounds.size.height != known {
                    window.defer(cx, move |_, cx| {
                        pane.update(cx, |pane, cx| {
                            pane.measured_card(key, bounds.size.height, cx);
                        });
                    });
                }
            },
            |_, _, _, _| {},
        );
        let theme = cx.theme();
        let colors = theme.colors;
        let accent = colors.interactive_accent;
        let card = div()
            .relative()
            .flex()
            .flex_col()
            .gap(px(6.))
            .px(px(10.))
            .py(px(8.))
            .border_1()
            .border_color(fade(colors.border_default, 70.))
            .rounded(theme.radius.r8)
            .bg(colors.bg_primary)
            .hover(move |style| style.border_color(colors.border_default))
            .when(is_expanded, |card| {
                card.bg(mix(accent, 4., colors.bg_primary))
                    .shadow(vec![ring(1., fade(accent, 22.)).inset()])
                    .child(self.track_expanded(cx))
            })
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(6.))
                    .child(div().flex_none().mt(px(-2.)).ml(px(-3.)).child(circle))
                    .child(title),
            )
            .child(details);
        let within = self.card_focus(record.key(), window, cx);
        let pane = cx.entity();
        let width = self.board().width;
        let dragged = DraggedTask::card(record, width);
        let key = ElementId::from(id);
        div()
            .id(key.clone())
            .track_focus(&within)
            .relative()
            .flex_none()
            .pb(px(CARD_GAP))
            .child(measure.absolute().inset_0())
            .homes(&key, is_dragged, DRAGGED_OPACITY, cx)
            .when(!is_expanded, |slot| {
                slot.on_drag(dragged, move |dragged, grip, window, cx| {
                    let from = (key.clone(), grip);
                    pane.update(cx, |pane, cx| pane.start_drag(dragged, from, window, cx))
                })
            })
            .child(card)
            .into_any_element()
    }
}

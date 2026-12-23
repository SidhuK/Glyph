use chrono::NaiveDate;
use glyph_core::{api::TaskView, tasks::views::TaskRow};
use gpui::{AnyElement, Context, IntoElement, Role, SharedString, Window, div, prelude::*, px};

use super::section::section_height;
use crate::{
    assets::IconName,
    t,
    tasks::{pane::TasksPane, row::ROW_HEIGHT, state::QuickAddPlace},
    theme::{
        ActiveTheme as _,
        motion::{BASE, Curve},
    },
    ui::{FocusRing as _, HoverFill, HoverFilled as _, Icon, Named as _, animate},
};

const FOOTER: f32 = 38.;
const EMPTY: f32 = 168.;

pub fn estimated_height(row: &TaskRow) -> f32 {
    match row {
        TaskRow::Section(section) => section_height(section, false),
        TaskRow::Task(_) | TaskRow::Add { .. } => ROW_HEIGHT,
        TaskRow::CompletedFooter { .. } => FOOTER,
        TaskRow::Empty(_) => EMPTY,
    }
}

impl TasksPane {
    fn render_add(
        &self,
        anchor: SharedString,
        due: NaiveDate,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let label = match self.tasks().read(cx).view() {
            TaskView::Today => t!("tasks.addToToday"),
            TaskView::Upcoming | TaskView::All | TaskView::Done => t!("tasks.addTask"),
        };
        let theme = cx.theme();
        let colors = theme.colors;
        let selector = format!("add-task-{due}");
        div()
            .id(anchor.clone())
            .debug_selector(move || selector)
            .flex()
            .h(px(ROW_HEIGHT))
            .items_center()
            .gap(px(8.))
            .pl(px(24.))
            .pr(px(6.))
            .rounded(theme.radius.md)
            .text_size(theme.scale.text.base)
            .text_color(colors.text_tertiary)
            .tab_index(0)
            .inner_focus_ring(cx)
            .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
            .hover(move |style| style.text_color(colors.text_secondary))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .w(px(16.))
                    .justify_center()
                    .child(Icon::new(IconName::PlusSignIcon).size(theme.scale.icon.sm)),
            )
            .named(Role::Button, label.clone())
            .child(label)
            .on_click(cx.listener(move |pane, _, _, cx| {
                let place = QuickAddPlace {
                    anchor: anchor.clone(),
                    due: Some(due),
                };
                pane.tasks()
                    .clone()
                    .update(cx, |tasks, cx| tasks.open_quick_add(place, cx));
            }))
    }

    fn render_footer(
        &self,
        count: usize,
        is_expanded: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let turn = animate(
            "completed-chevron",
            f32::from(u8::from(is_expanded)) / 4.,
            (BASE, Curve::Ease),
            window,
            cx,
        );
        let theme = cx.theme();
        let colors = theme.colors;
        div()
            .id("completed-footer")
            .debug_selector(|| "completed-footer".into())
            .flex()
            .h(px(ROW_HEIGHT))
            .mt(px(8.))
            .items_center()
            .gap(px(8.))
            .px(px(6.))
            .rounded(theme.radius.md)
            .text_size(theme.scale.text.sm)
            .text_color(colors.text_tertiary)
            .tab_index(0)
            .inner_focus_ring(cx)
            .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
            .hover(move |style| style.text_color(colors.text_secondary))
            .child(
                Icon::new(IconName::ArrowRight01Icon)
                    .size(theme.scale.icon.xs)
                    .turn(turn),
            )
            .named(Role::Button, t!("tasks.completedToday", count = count))
            .child(t!("tasks.completedToday", count = count))
            .on_click(cx.listener(|pane, _, _, cx| {
                pane.tasks()
                    .clone()
                    .update(cx, |tasks, cx| tasks.toggle_completed(cx));
            }))
    }

    pub fn render_row(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let rows = self.tasks().read(cx).rows().clone();
        match &rows[index] {
            TaskRow::Section(section) => self
                .render_section(section, index == 0, cx)
                .into_any_element(),
            TaskRow::Task(item) => self.render_task(item, window, cx),
            TaskRow::Add { due } => {
                let anchor = SharedString::from(rows[index].id());
                let is_open = self
                    .tasks()
                    .read(cx)
                    .quick_add()
                    .is_some_and(|place| place.anchor == anchor);
                match is_open {
                    true => self
                        .quick_add_at(&anchor, Some(*due), window, cx)
                        .into_any_element(),
                    false => self.render_add(anchor, *due, cx).into_any_element(),
                }
            }
            TaskRow::CompletedFooter { count, is_expanded } => self
                .render_footer(*count, *is_expanded, window, cx)
                .into_any_element(),
            TaskRow::Empty(empty) => div()
                .child(self.render_empty(*empty, cx))
                .into_any_element(),
        }
    }
}

pub fn row_above(rows: &[TaskRow], index: usize, room: f32) -> (usize, f32) {
    let mut covered = 0.;
    for above in (0..index).rev() {
        covered += estimated_height(&rows[above]);
        if covered >= room {
            return (above, covered - room);
        }
    }
    (0, 0.)
}

#[cfg(test)]
mod tests {
    use glyph_core::dates::parse_iso_date;

    use super::*;

    #[test]
    fn a_day_is_shown_below_the_strip() {
        let due = parse_iso_date("2026-08-20").unwrap();
        let rows = vec![TaskRow::Add { due }; 6];
        assert_eq!(row_above(&rows, 5, 50.), (3, 10.));
        assert_eq!(row_above(&rows, 1, 90.), (0, 0.));
    }
}

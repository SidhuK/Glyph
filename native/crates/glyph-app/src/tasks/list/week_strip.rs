use chrono::{Datelike as _, Days, NaiveDate};
use glyph_core::{
    api::TaskFieldEdits,
    dates::{
        iso_date,
        localized::{DateStyle, format_localized},
    },
};
use gpui::{Context, FontWeight, IntoElement, ListOffset, Role, SharedString, div, prelude::*, px};

use super::rows::row_above;
use crate::{
    assets::IconName,
    i18n::app_language,
    t,
    tasks::{
        drag::DraggedTask,
        pane::{PaneItem, TasksPane},
        state::WEEK_DAYS,
        widgets::full_date,
    },
    theme::{ActiveTheme as _, color::fade},
    ui::{
        FocusRing as _, HoverFill, HoverFilled as _, Icon, Named as _, Pressable, landed, tabular,
    },
};

const STRIP_HEIGHT: f32 = 103.;
const NAV: f32 = 24.;
const DOT: f32 = 4.;
const MOST_DOTS: usize = 4;

impl TasksPane {
    fn show_day(&mut self, day: NaiveDate, cx: &mut Context<Self>) {
        let tasks = self.tasks().read(cx);
        let Some(row) = tasks.row_of_day(day) else {
            return;
        };
        let (above, offset) = row_above(tasks.rows(), row, STRIP_HEIGHT);
        if let Some(item_ix) = self.position_of(PaneItem::Row(above)) {
            self.list().scroll_to(ListOffset {
                item_ix,
                offset_in_item: px(offset),
            });
            cx.notify();
        }
    }

    fn show_week(&mut self, start: NaiveDate, cx: &mut Context<Self>) {
        self.tasks()
            .clone()
            .update(cx, |tasks, cx| tasks.show_week(start, cx));
        self.sync_items(cx);
        cx.notify();
    }

    fn drop_on_day(
        &mut self,
        dragged: &DraggedTask,
        day: NaiveDate,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let due = Some(iso_date(day));
        cx.notify();
        if dragged.record.due == due {
            return;
        }
        landed(cx);
        let fields = TaskFieldEdits {
            due: Some(due),
            ..Default::default()
        };
        let records = [dragged.record.clone()];
        self.tasks().clone().update(cx, |tasks, cx| {
            tasks.set_fields(&records, &fields, window, cx);
        });
    }

    fn render_day(&self, day: NaiveDate, cx: &Context<Self>) -> impl IntoElement + use<> {
        let tasks = self.tasks().read(cx);
        let (is_today, count) = (day == tasks.today(), tasks.open_count(day));
        let theme = cx.theme();
        let (colors, text) = (theme.colors, theme.scale.text);
        let (quiet, strong) = match is_today {
            true => (colors.palette_green, colors.palette_green),
            false => (colors.text_tertiary, colors.text_primary),
        };
        let dots = (0..count.min(MOST_DOTS)).map(|_| div().size(px(DOT)).rounded_full().bg(quiet));
        let name = format_localized(day, app_language(), DateStyle::ShortWeekday).to_uppercase();
        let target = fade(colors.interactive_accent, 45.);
        let date = full_date(day, cx);
        let spoken = t!("tasks.upcoming.dayLabel", count = count as i64, date = date);
        let selector = format!("week-day-{day}");
        div()
            .id(SharedString::from(iso_date(day)))
            .debug_selector(move || selector)
            .named(Role::Button, spoken)
            .relative()
            .flex()
            .flex_1()
            .flex_col()
            .min_w_0()
            .items_center()
            .gap(px(3.))
            .py(px(6.))
            .rounded(theme.radius.md)
            .border_1()
            .border_color(gpui::transparent_black())
            .when(is_today, |day| day.bg(fade(colors.palette_green, 8.)))
            .tab_index(0)
            .inner_focus_ring(cx)
            .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
            .drag_over::<DraggedTask>(move |style, _, _, _| {
                style.border_color(target).bg(colors.state_selected)
            })
            .on_drop(cx.listener(move |pane, dragged: &DraggedTask, window, cx| {
                pane.drop_on_day(dragged, day, window, cx);
            }))
            .on_click(cx.listener(move |pane, _, _, cx| pane.show_day(day, cx)))
            .child(
                div()
                    .text_size(text.xs2)
                    .line_height(theme.scale.leading(text.xs2, 1.2))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(quiet)
                    .child(name),
            )
            .child(
                div()
                    .text_size(text.base)
                    .line_height(theme.scale.leading(text.base, 1.2))
                    .font_weight(match is_today {
                        true => FontWeight::SEMIBOLD,
                        false => FontWeight::MEDIUM,
                    })
                    .text_color(strong)
                    .font_features(tabular())
                    .child(day.day().to_string()),
            )
            .child(
                div()
                    .flex()
                    .h(px(DOT))
                    .gap(px(2.))
                    .children(dots.collect::<Vec<_>>()),
            )
    }

    fn render_week_nav(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let tasks = self.tasks().read(cx);
        let (start, today) = (tasks.week_start(), tasks.today());
        let theme = cx.theme();
        let colors = theme.colors;
        let button = |id: &'static str| {
            Pressable::new(id)
                .selector(id)
                .h(px(NAV))
                .text_color(colors.text_secondary)
                .text_size(theme.scale.text.xs)
                .hover_fill(colors.bg_hover)
                .hover_ink(colors.text_primary)
        };
        let arrow = |id, icon| {
            button(id)
                .w(px(NAV))
                .justify_center()
                .child(Icon::new(icon).size(theme.scale.icon.sm))
        };
        let (previous, current, next) = (cx.entity(), cx.entity(), cx.entity());
        div()
            .flex()
            .items_center()
            .gap(px(2.))
            .child(
                arrow("previous-week", IconName::ArrowLeft01Icon)
                    .disabled(start <= today)
                    .hint(t!("tasks.upcoming.previousWeek"))
                    .on_click(move |_, _, cx| {
                        let start = (start - Days::new(WEEK_DAYS)).max(today);
                        previous.update(cx, |pane, cx| pane.show_week(start, cx));
                    }),
            )
            .child(
                button("this-week")
                    .px(px(8.))
                    .disabled(start == today)
                    .text(t!("tasks.date.today"))
                    .on_click(move |_, _, cx| {
                        current.update(cx, |pane, cx| {
                            pane.show_week(today, cx);
                            pane.show_day(today, cx);
                        });
                    }),
            )
            .child(
                arrow("next-week", IconName::ArrowRight01Icon)
                    .hint(t!("tasks.upcoming.nextWeek"))
                    .on_click(move |_, _, cx| {
                        let start = start + Days::new(WEEK_DAYS);
                        next.update(cx, |pane, cx| pane.show_week(start, cx));
                    }),
            )
    }

    pub fn render_week_strip(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let start = self.tasks().read(cx).week_start();
        let nav = self.render_week_nav(cx);
        let days: Vec<_> = (0..WEEK_DAYS)
            .map(|day| self.render_day(start + Days::new(day), cx))
            .collect();
        let theme = cx.theme();
        let month = format_localized(start, app_language(), DateStyle::LongMonthYear);
        div()
            .flex()
            .flex_col()
            .w_full()
            .h(px(STRIP_HEIGHT))
            .overflow_hidden()
            .gap(px(6.))
            .pt(px(6.))
            .pb(px(8.))
            .border_b_1()
            .border_color(theme.colors.border_light)
            .bg(theme.colors.bg_primary)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .h(px(26.))
                    .items_center()
                    .justify_between()
                    .pl(px(2.))
                    .child(
                        div()
                            .text_size(theme.scale.text.sm)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.colors.text_primary)
                            .child(month),
                    )
                    .child(nav),
            )
            .child(div().flex().gap(px(4.)).children(days))
    }
}

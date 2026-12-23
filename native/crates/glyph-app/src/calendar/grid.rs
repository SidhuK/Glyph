use chrono::{Datelike as _, NaiveDate};
use glyph_core::{
    activity::CalendarDayTone,
    dates::{
        iso_date,
        month_grid::{MIDWEEK_OFFSET, is_same_month},
        periods::PeriodKind,
    },
    settings::SidebarCalendarLayout,
};
use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, IntoElement, MouseButton, Role, SharedString, div,
    prelude::*, px, rems,
};

use super::view::Calendar;
use crate::{
    i18n::{DateStyle, format_date},
    t,
    theme::ActiveTheme as _,
    ui::{FocusRing as _, HoverFill, HoverFilled as _, Named as _, Pressable, tabular},
};

pub(super) const WEEK_COLUMN: f32 = 22.;
const DAY_SIZE: f32 = 1.375;
const CELL_GAP: f32 = 3.;
const MARKER: f32 = 3.;
const MARKER_DROP: f32 = 5.;
const WEEK_NUMBER_SCALE: f32 = 0.9;

impl Calendar {
    pub(super) fn tab_stop(&self, cx: &gpui::App) -> NaiveDate {
        let in_view = |date: &NaiveDate| self.is_in_view(*date, cx);
        let weeks = self.weeks(cx);
        self.focused
            .filter(in_view)
            .or(Some(self.selected).filter(in_view))
            .or_else(|| weeks.iter().flatten().copied().find(in_view))
            .unwrap_or(weeks[0][0])
    }

    pub(super) fn render_grid(&mut self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let weeks = self.weeks(cx);
        let tab_stop = self.tab_stop(cx);
        let headings = self.render_weekdays(&weeks[0], cx);
        let mut rows: Vec<AnyElement> = Vec::with_capacity(weeks.len() + 1);
        for week in &weeks {
            rows.push(self.render_week(week, tab_stop, cx).into_any_element());
            let column = week.iter().position(|day| *day == self.selected);
            if let Some(column) = column.filter(|_| self.shows_summary(cx)) {
                rows.push(self.render_drawer(column, cx).into_any_element());
            }
        }
        let error = self.loaded.error().map(|error| {
            let theme = cx.theme();
            div()
                .py(px(3.))
                .px(px(6.))
                .text_size(theme.scale.text.xs)
                .text_color(theme.colors.text_tertiary)
                .child(t!("calendar.loadFailed", message = error))
        });
        div()
            .key_context("CalendarGrid")
            .flex()
            .flex_col()
            .mt(px(4.))
            .on_key_down(cx.listener(Self::pressed))
            .child(headings)
            .children(rows)
            .children(error)
    }

    fn render_weekdays(
        &self,
        week: &[NaiveDate; 7],
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let names = week.map(|day| {
            div()
                .flex()
                .flex_1()
                .justify_center()
                .child(format_date(day, DateStyle::WeekdayNarrow))
        });
        div()
            .flex()
            .pb(px(2.))
            .text_size(theme.scale.text.xs2)
            .line_height(theme.scale.leading(theme.scale.text.xs2, 1.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.colors.text_tertiary)
            .child(div().flex_none().w(px(WEEK_COLUMN)))
            .children(names)
    }

    fn render_week(
        &self,
        week: &[NaiveDate; 7],
        tab_stop: NaiveDate,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let days = week.map(|day| self.render_day(day, day == tab_stop, cx).into_any_element());
        div()
            .flex()
            .items_center()
            .py(px(CELL_GAP))
            .child(self.render_week_number(week[MIDWEEK_OFFSET as usize], cx))
            .children(days)
    }

    fn render_week_number(&self, midweek: NaiveDate, cx: &Context<Self>) -> AnyElement {
        let number = midweek.iso_week().week();
        let theme = cx.theme();
        let cell = div()
            .flex()
            .flex_none()
            .w(px(WEEK_COLUMN))
            .h(rems(DAY_SIZE))
            .items_center()
            .justify_center()
            .text_size(theme.scale.text.xs2 * WEEK_NUMBER_SCALE)
            .font_features(tabular())
            .text_color(theme.colors.text_placeholder);
        if !self.has_notes_for(PeriodKind::Week, cx) {
            return cell.child(number.to_string()).into_any_element();
        }
        let button = Pressable::new(("week-number", number as usize))
            .size_full()
            .justify_center()
            .child(number.to_string())
            .selector(format!("week-number-{number}"))
            .hover_fill(theme.colors.bg_hover)
            .hover_ink(theme.colors.text_primary)
            .hint(t!("calendar.openWeeklyNoteForWeek", week = number))
            .on_click(cx.listener(move |calendar, _, window, cx| {
                calendar.open_week(midweek, window, cx);
            }));
        cell.font_weight(FontWeight::MEDIUM)
            .child(button)
            .into_any_element()
    }

    fn render_day(
        &self,
        date: NaiveDate,
        is_tab_stop: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        let (is_selected, is_today) = (date == self.selected, date == self.today);
        let is_outside =
            self.layout(cx) == SidebarCalendarLayout::Month && !is_same_month(date, self.anchor);
        let (ink, weight) = match (is_selected, is_today, is_outside) {
            (true, ..) => (colors.bg_primary, FontWeight::SEMIBOLD),
            (_, true, _) => (colors.text_primary, FontWeight::BOLD),
            (.., true) => (colors.text_placeholder, FontWeight::MEDIUM),
            _ => (colors.text_secondary, FontWeight::MEDIUM),
        };
        let marker = self.loaded.tone(date).map(|tone| match tone {
            CalendarDayTone::Daily => colors.text_primary,
            CalendarDayTone::Note => colors.text_placeholder,
        });
        let key = SharedString::from(iso_date(date));
        let selector = format!("calendar-day-{key}");
        let day = div()
            .id(key)
            .debug_selector(move || selector)
            .named(Role::GridCell, format_date(date, DateStyle::Full))
            .aria_selected(is_selected)
            .relative()
            .flex()
            .size(rems(DAY_SIZE))
            .items_center()
            .justify_center()
            .rounded(theme.radius.md)
            .text_size(theme.scale.text.xs)
            .line_height(theme.scale.text.xs)
            .font_weight(weight)
            .font_features(tabular())
            .text_color(ink)
            .map(|day| match is_selected {
                true => day.bg(colors.text_primary).focus_ring(cx),
                false => day
                    .hover_fill(HoverFill::new(colors.bg_active, theme.radius.md))
                    .inner_focus_ring(cx),
            })
            .when(is_tab_stop, |day| {
                day.track_focus(&self.day_focus).tab_index(0)
            })
            .on_click(
                cx.listener(move |calendar, event: &ClickEvent, window, cx| {
                    if !event.is_keyboard() {
                        calendar.select(date, window, cx);
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |calendar, event, window, cx| {
                    calendar.show_day_menu(date, event, window, cx);
                }),
            )
            .child(date.day().to_string())
            .children(marker.map(|marker| {
                div()
                    .absolute()
                    .bottom(px(-MARKER_DROP))
                    .left_0()
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(div().size(px(MARKER)).rounded_full().bg(marker))
            }));
        div().flex().flex_1().justify_center().child(day)
    }
}

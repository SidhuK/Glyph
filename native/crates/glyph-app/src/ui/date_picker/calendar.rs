use std::time::Duration;

use chrono::{Datelike as _, NaiveDate};
use gpui::{
    Context, FontWeight, IntoElement, Role, SharedString, Window, div, point, prelude::*, px, rems,
};

use super::{
    DatePicker,
    model::{PickerFocus, is_same_month, shift_month, visible_weeks},
};
use crate::{
    assets::IconName,
    i18n::{DateStyle, current_language, first_weekday, format_date},
    t,
    theme::{ActiveTheme as _, motion::Curve},
    ui::{Hint, HoverFill, HoverFilled as _, IconButton, Named as _, drift, presence},
};

const DAY_SIZE_REMS: f32 = 1.5;
const ROW_GAP: f32 = 6.;
const SLIDE: Duration = Duration::from_millis(180);
const SLIDE_SHIFT: f32 = 24.;

impl DatePicker {
    pub(super) fn render_calendar(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let weeks = visible_weeks(self.view.month, first_weekday(current_language()));
        let headings: Vec<_> = weeks[0]
            .iter()
            .map(|date| self.render_weekday(*date, cx).into_any_element())
            .collect();
        let rows: Vec<_> = weeks
            .into_iter()
            .map(|week| {
                let days = week.map(|date| self.render_day(date, cx).into_any_element());
                div().flex().w_full().children(days)
            })
            .collect();
        let (shown, side) = match self.turned {
            Some(turned) => {
                let id = ("month", turned.month.num_days_from_ce() as usize);
                let slide = (SLIDE, Curve::OutQuint);
                let shown = presence(id, true, slide, slide, window, cx);
                (shown, if turned.forward { 1. } else { -1. })
            }
            None => (1., 0.),
        };
        let rows = div().flex().flex_col().children(rows);
        let shift = point(px(side * SLIDE_SHIFT * (1. - shown)), px(0.));
        let rows = div()
            .w_full()
            .overflow_hidden()
            .child(drift(rows, shown, shift));
        div()
            .flex()
            .flex_col()
            .pt(px(2.))
            .px(px(4.))
            .child(self.render_header(cx))
            .child(div().flex().w_full().mt(px(2.)).children(headings))
            .child(rows)
    }

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let step = |id: &'static str, icon, forward: bool, hint: SharedString| {
            IconButton::new(id, icon)
                .size(px(20.))
                .icon_size(cx.theme().scale.icon.sm)
                .color(cx.theme().colors.text_tertiary)
                .hint(Hint::new(hint))
                .on_click(cx.listener(move |picker: &mut Self, _, _, cx| {
                    picker.look_at(shift_month(picker.view.month, forward));
                    cx.notify();
                }))
        };
        let previous = step(
            "previous-month",
            IconName::ArrowLeft01Icon,
            false,
            t!("editor:taskDatePicker.previousMonth"),
        );
        let next = step(
            "next-month",
            IconName::ArrowRight01Icon,
            true,
            t!("editor:taskDatePicker.nextMonth"),
        );
        let theme = cx.theme();
        div()
            .flex()
            .items_center()
            .justify_between()
            .pl(px(4.))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(theme.scale.text.sm)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format_date(self.view.month, DateStyle::MonthYear)),
            )
            .child(div().flex().gap(px(2.)).child(previous).child(next))
    }

    fn render_weekday(&self, date: NaiveDate, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        div()
            .flex()
            .flex_1()
            .justify_center()
            .pb(px(2.))
            .text_size(theme.scale.text.xs2)
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.colors.text_tertiary)
            .child(format_date(date, DateStyle::WeekdayNarrow))
    }

    fn render_day(&self, date: NaiveDate, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        let selected = self.value == Some(date);
        let active = self.view.focus == PickerFocus::Day(date);
        let today = self.today == date;
        let ink = match (selected, today, is_same_month(date, self.view.month)) {
            (true, _, _) => colors.bg_primary,
            (_, true, _) => colors.text_primary,
            (_, _, true) => colors.text_secondary,
            (_, _, false) => colors.text_placeholder,
        };
        let weight = match (selected, today) {
            (true, _) => FontWeight::SEMIBOLD,
            (_, true) => FontWeight::BOLD,
            _ => FontWeight::NORMAL,
        };
        div()
            .flex()
            .flex_1()
            .justify_center()
            .py(px(ROW_GAP / 2.))
            .child(
                div()
                    .id(("day", date.num_days_from_ce() as usize))
                    .named(Role::Button, format_date(date, DateStyle::Full))
                    .aria_selected(selected)
                    .when(active, |day| day.aria_active_descendant())
                    .flex()
                    .size(rems(DAY_SIZE_REMS))
                    .items_center()
                    .justify_center()
                    .rounded(theme.radius.md)
                    .text_size(theme.scale.text.xs)
                    .text_color(ink)
                    .font_weight(weight)
                    .cursor_pointer()
                    .when(selected, |day| day.bg(colors.text_primary))
                    .when(!selected && active, |day| day.bg(colors.bg_hover))
                    .when(!selected, |day| {
                        day.hover_fill(HoverFill::new(colors.bg_active, theme.radius.md))
                    })
                    .child(date.day().to_string())
                    .on_mouse_move(cx.listener(move |picker, _, _, cx| {
                        picker.focus_on(PickerFocus::Day(date), cx)
                    }))
                    .on_click(cx.listener(move |picker, _, _, cx| picker.select(date, cx))),
            )
    }
}

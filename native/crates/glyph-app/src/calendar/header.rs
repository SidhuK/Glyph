use chrono::{Datelike as _, NaiveDate};
use glyph_core::{
    dates::{
        localized::{DateStyle, format_localized, format_localized_range},
        month_grid::{MIDWEEK_OFFSET, step_visible_range},
        periods::PeriodKind,
    },
    settings::SidebarCalendarLayout,
};
use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, IntoElement, SharedString, Window, div,
    prelude::*, px,
};

use super::view::{Calendar, CalendarEvent, Place};
use crate::{
    assets::IconName,
    i18n::app_language,
    t,
    theme::{
        ActiveTheme as _,
        motion::{Curve, FAST},
    },
    ui::{Icon, Pressable, animate},
};

const CONTROL: f32 = 20.;
const QUARTER_TURN: f32 = 0.25;

#[derive(Clone, Copy, PartialEq, Eq)]
enum TitleAction {
    ShowMonth,
    Open { monthly: bool, quarterly: bool },
}

fn month_title(date: NaiveDate) -> (String, String, String) {
    let title = format_localized(date, app_language(), DateStyle::LongMonthYear);
    let year = date.year().to_string();
    match title.split_once(&year) {
        Some((before, after)) => (before.to_owned(), year, after.to_owned()),
        None => (title, String::new(), String::new()),
    }
}

impl Calendar {
    fn title_action(&self, cx: &Context<Self>) -> Option<TitleAction> {
        match self.layout(cx) {
            SidebarCalendarLayout::Week => Some(TitleAction::ShowMonth),
            SidebarCalendarLayout::Month => {
                let monthly = self.has_notes_for(PeriodKind::Month, cx);
                let quarterly = self.has_notes_for(PeriodKind::Quarter, cx);
                (monthly || quarterly).then_some(TitleAction::Open { monthly, quarterly })
            }
        }
    }

    fn run_title_action(
        &mut self,
        action: TitleAction,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            TitleAction::ShowMonth => cx.emit(CalendarEvent::ShowsMonth),
            TitleAction::Open { monthly, quarterly } => {
                let kind = match quarterly && (event.modifiers().alt || !monthly) {
                    true => PeriodKind::Quarter,
                    false => PeriodKind::Month,
                };
                self.open_period(kind, self.anchor, window, cx);
            }
        }
    }

    fn render_title(&self, cx: &mut Context<Self>) -> AnyElement {
        let (before, muted, after) = match self.layout(cx) {
            SidebarCalendarLayout::Month => month_title(self.anchor),
            SidebarCalendarLayout::Week => {
                let week = self.weeks(cx)[0];
                let midweek = week[MIDWEEK_OFFSET as usize];
                let number = midweek.iso_week().week();
                let range =
                    format_localized_range(week[0], week[6], app_language(), DateStyle::MonthDay);
                let number = t!("calendar.weekNumber", week = number).to_string();
                (format!("{range} "), number, String::new())
            }
        };
        let spoken = format!("{before}{muted}{after}");
        let theme = cx.theme();
        let colors = theme.colors;
        let words = div()
            .flex()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_size(theme.scale.text.sm)
            .line_height(theme.scale.leading(theme.scale.text.sm, 1.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(colors.text_primary)
            .child(div().truncate().child(SharedString::from(before)))
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(colors.text_tertiary)
                    .child(muted),
            )
            .child(SharedString::from(after));
        let Some(action) = self.title_action(cx) else {
            return words.into_any_element();
        };
        let (monthly, quarterly) = (
            t!("calendar.openMonthlyNote"),
            t!("calendar.openQuarterlyNote"),
        );
        let hint: SharedString = match action {
            TitleAction::ShowMonth => t!("sidebarCalendar.menu.showMonth"),
            TitleAction::Open { monthly: false, .. } => quarterly,
            TitleAction::Open {
                quarterly: false, ..
            } => monthly,
            TitleAction::Open { .. } => format!("{monthly}\n⌥ {quarterly}").into(),
        };
        Pressable::new("calendar-title")
            .selector("calendar-title")
            .flex_shrink(1.)
            .min_w_0()
            .ml(px(-4.))
            .px(px(4.))
            .py(px(1.))
            .hover_fill(colors.bg_hover)
            .hint(hint)
            .on_click(cx.listener(move |calendar, event, window, cx| {
                calendar.run_title_action(action, event, window, cx);
            }))
            .label(spoken)
            .child(words)
            .into_any_element()
    }

    fn render_step(
        &self,
        id: &'static str,
        icon: IconName,
        delta: i32,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let is_week = self.layout(cx) == SidebarCalendarLayout::Week;
        let hint = match (is_week, delta < 0) {
            (true, true) => t!("calendar.previousWeek"),
            (true, false) => t!("calendar.nextWeek"),
            (false, true) => t!("calendar.previousMonth"),
            (false, false) => t!("calendar.nextMonth"),
        };
        Pressable::new(id)
            .selector(id)
            .size(px(CONTROL))
            .justify_center()
            .text_color(theme.colors.text_tertiary)
            .hover_fill(theme.colors.bg_hover)
            .hover_ink(theme.colors.text_primary)
            .hint(hint)
            .on_click(cx.listener(move |calendar, _, _, cx| {
                calendar.focused = None;
                let anchor = step_visible_range(calendar.anchor, delta, calendar.layout(cx));
                calendar.show(anchor, cx);
            }))
            .child(Icon::new(icon).size(theme.scale.icon.sm))
    }

    fn render_today(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        Pressable::new("calendar-today")
            .selector("calendar-today")
            .h(px(CONTROL))
            .px(px(7.))
            .rounded_full()
            .text_size(theme.scale.text.xs)
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.colors.text_secondary)
            .hover_fill(theme.colors.bg_hover)
            .hover_ink(theme.colors.text_primary)
            .on_click(cx.listener(|calendar, _, window, cx| calendar.go_to_today(window, cx)))
            .text(t!("calendar.today"))
    }

    fn render_fold(
        &self,
        is_folded: bool,
        turn: f32,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let hint = match is_folded {
            true => t!("sidebarCalendar.expand"),
            false => t!("sidebarCalendar.collapse"),
        };
        Pressable::new("calendar-fold")
            .selector("calendar-fold")
            .size(px(CONTROL))
            .justify_center()
            .text_color(theme.colors.text_tertiary)
            .hover_fill(theme.colors.bg_hover)
            .hover_ink(theme.colors.text_primary)
            .hint(hint)
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(CalendarEvent::Folds(!is_folded))))
            .child(
                Icon::new(IconName::ArrowDown01Icon)
                    .size(theme.scale.icon.sm)
                    .turn(turn),
            )
    }

    pub(super) fn render_header(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let is_folded = self.is_folded(cx);
        let shows_today = self.selected != self.today || !self.is_in_view(self.today, cx);
        let folded = animate(
            "calendar-fold",
            if is_folded { 1. } else { 0. },
            (FAST, Curve::Ease),
            window,
            cx,
        );
        let title = self.render_title(cx);
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(2.))
            .pl(px(4.))
            .child(title)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(2.))
                    .when(folded < 1., |controls| {
                        controls.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(2.))
                                .opacity(1. - folded)
                                .when(shows_today, |nav| nav.child(self.render_today(cx)))
                                .child(self.render_step(
                                    "calendar-previous",
                                    IconName::ArrowLeft01Icon,
                                    -1,
                                    cx,
                                ))
                                .child(self.render_step(
                                    "calendar-next",
                                    IconName::ArrowRight01Icon,
                                    1,
                                    cx,
                                )),
                        )
                    })
                    .when(self.place == Place::Sidebar, |controls| {
                        controls.child(self.render_fold(is_folded, folded * -QUARTER_TURN, cx))
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_year_of_a_month_title_is_muted() {
        let date = NaiveDate::from_ymd_opt(2026, 10, 17).unwrap();
        let (before, year, after) = month_title(date);
        assert_eq!((before.as_str(), after.as_str()), ("October ", ""));
        assert_eq!(year, "2026");
    }
}

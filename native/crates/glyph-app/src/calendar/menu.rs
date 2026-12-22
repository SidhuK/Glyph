use chrono::NaiveDate;
use glyph_core::{activity::CalendarDayTone, dates::periods::PeriodKind};
use gpui::{Context, MouseDownEvent, Window};

use super::view::Calendar;
use crate::{
    t,
    ui::{Menu, MenuItem, show_context_menu},
};

impl Calendar {
    pub(super) fn show_day_menu(
        &mut self,
        date: NaiveDate,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        let (daily, weekly) = (cx.entity(), cx.entity());
        let label = match self.loaded.tone(date) {
            Some(CalendarDayTone::Daily) => t!("calendar.menu.openDailyNote"),
            _ => t!("calendar.menu.createDailyNote"),
        };
        let mut menu = Menu::new().item(MenuItem::new(label, move |window, cx| {
            daily.update(cx, |calendar, cx| {
                calendar.open_period(PeriodKind::Day, date, window, cx);
            });
        }));
        if self.has_notes_for(PeriodKind::Week, cx) {
            menu = menu.item(MenuItem::new(
                t!("calendar.menu.openWeeklyNote"),
                move |window, cx| {
                    weekly.update(cx, |calendar, cx| calendar.open_week(date, window, cx));
                },
            ));
        }
        show_context_menu(menu, event.position, window, cx);
    }
}

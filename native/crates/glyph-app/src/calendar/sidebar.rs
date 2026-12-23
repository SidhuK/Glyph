use glyph_core::{
    api::SidebarCalendarSettings,
    settings::{
        SidebarCalendarLayout, SidebarItem,
        app_settings::{SIDEBAR_CALENDAR, SIDEBAR_VISIBILITY},
    },
};
use gpui::{
    AppContext as _, Context, Entity, IntoElement, MouseButton, MouseDownEvent, Render,
    Subscription, Window, div, prelude::*, px,
};

use super::view::{Calendar, CalendarEvent, Place};
use crate::{
    app::{save_setting, settings},
    shell::ShellContext,
    t,
    ui::{Menu, MenuItem, show_context_menu},
};

pub struct SidebarCalendar {
    calendar: Entity<Calendar>,
    _events: Subscription,
}

fn change(
    change: impl FnOnce(&mut SidebarCalendarSettings),
    window: &mut Window,
    cx: &mut gpui::App,
) {
    let mut calendar = settings(cx).ui.sidebar_calendar.clone();
    change(&mut calendar);
    save_setting(
        &SIDEBAR_CALENDAR,
        calendar,
        t!("sidebarCalendar.updateFailed"),
        window,
        cx,
    );
}

impl SidebarCalendar {
    pub fn new(context: &ShellContext, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let calendar = cx.new(|cx| Calendar::new(context, Place::Sidebar, cx));
        let events = cx.subscribe_in(&calendar, window, |_, _, event, window, cx| match event {
            CalendarEvent::Leaves => {}
            CalendarEvent::ShowsMonth => change(
                |calendar| calendar.layout = SidebarCalendarLayout::Month,
                window,
                cx,
            ),
            CalendarEvent::Folds(is_folded) => {
                change(|calendar| calendar.collapsed = *is_folded, window, cx)
            }
        });
        Self {
            calendar,
            _events: events,
        }
    }

    fn show_menu(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let is_week = settings(cx).ui.sidebar_calendar.layout == SidebarCalendarLayout::Week;
        let (label, layout) = match is_week {
            true => (
                t!("sidebarCalendar.menu.showMonth"),
                SidebarCalendarLayout::Month,
            ),
            false => (
                t!("sidebarCalendar.menu.showWeekStrip"),
                SidebarCalendarLayout::Week,
            ),
        };
        let menu = Menu::new()
            .item(MenuItem::new(label, move |window, cx| {
                change(|calendar| calendar.layout = layout, window, cx);
            }))
            .separator()
            .item(MenuItem::new(
                t!("sidebarCalendar.menu.hide"),
                |window, cx| {
                    let mut visible = settings(cx).ui.sidebar_visibility.clone();
                    visible.set(SidebarItem::Calendar, false);
                    save_setting(
                        &SIDEBAR_VISIBILITY,
                        visible,
                        t!("sidebarCalendar.updateFailed"),
                        window,
                        cx,
                    );
                },
            ));
        show_context_menu(menu, event.position, window, cx);
    }
}

impl Render for SidebarCalendar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .debug_selector(|| "sidebar-calendar".into())
            .flex_none()
            .min_w_0()
            .pt(px(6.))
            .pb(px(4.))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::show_menu))
            .child(self.calendar.clone())
    }
}

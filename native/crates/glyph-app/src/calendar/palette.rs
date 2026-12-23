use gpui::{
    App, AppContext as _, Context, Entity, Focusable as _, IntoElement, Render, Subscription,
    Window, div, prelude::*, px,
};
use gpui_component::WindowExt as _;

use super::view::{Calendar, CalendarEvent, Place};
use crate::{
    shell::ShellContext,
    theme::{ActiveTheme as _, color::fade},
    ui::{SheetFrame, open_sheet},
};

const WIDTH: f32 = 320.;
const WINDOW_MARGIN: f32 = 48.;
const RADIUS: f32 = 20.;

struct CalendarPalette {
    calendar: Entity<Calendar>,
    _events: Option<Subscription>,
}

pub fn open_calendar(context: &ShellContext, window: &mut Window, cx: &mut App) {
    let calendar = cx.new(|cx| Calendar::new(context, Place::Palette, cx));
    let palette = cx.new(|_| CalendarPalette {
        calendar: calendar.clone(),
        _events: None,
    });
    let frame = |window: &Window, _: &App| {
        let widest = window.viewport_size().width - px(WINDOW_MARGIN);
        SheetFrame::new(px(WIDTH).min(widest))
            .radius(px(RADIUS))
            .closes_on_escape()
    };
    let id = open_sheet(&palette, window, cx, frame, |_, _| {});
    let events = window.subscribe(&calendar, cx, move |_, event, window, cx| {
        if matches!(event, CalendarEvent::Leaves) {
            window.close_dialog_by_id(id, cx);
        }
    });
    palette.update(cx, |palette, _| palette._events = Some(events));
    calendar.focus_handle(cx).focus(window, cx);
}

impl Render for CalendarPalette {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .debug_selector(|| "calendar-palette".into())
            .pt(px(12.))
            .px(px(10.))
            .pb(px(10.))
            .rounded(px(RADIUS))
            .border_1()
            .border_color(fade(theme.colors.border_light, 82.))
            .bg(theme.colors.bg_primary)
            .child(self.calendar.clone())
    }
}

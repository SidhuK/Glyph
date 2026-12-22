mod grid;
mod header;
mod keys;
mod loading;
mod menu;
mod palette;
mod sidebar;
mod summary;
#[cfg(test)]
mod tests;
mod view;

use gpui::{App, AppContext as _};

use self::{palette::open_calendar, sidebar::SidebarCalendar};
use crate::shell::{register_calendar_palette, register_sidebar_calendar};

pub fn init(cx: &mut App) {
    register_sidebar_calendar(cx, |context, window, cx| {
        let context = context.clone();
        cx.new(|cx| SidebarCalendar::new(&context, window, cx))
    });
    register_calendar_palette(cx, open_calendar);
}

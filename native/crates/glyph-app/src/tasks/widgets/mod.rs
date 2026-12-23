mod chips;
mod date_popover;
mod glyph;
mod paths;
mod search_list;
mod search_panel;
mod tone;

pub use chips::{date_chip, invalid_date_chip, note_chip, subtask_chip};
pub use date_popover::{date_panel, date_popover};
pub use glyph::{TaskGlyph, status_circle, toggle_label};
pub use paths::{PathKind, SpacePaths};
pub use search_list::{SearchItem, SearchList, SearchListEvent};
pub use search_panel::{AfterPick, search_panel, tag_panel};
pub use tone::{compact_date, due_label, due_tone, full_date};

use glyph_core::{
    api::TaskStatusKind,
    tasks::priority::{MENU_PRIORITIES, PriorityLevel},
};
use gpui::{App, Hsla, IntoElement, SharedString, Window, div, prelude::*};

use crate::{
    i18n::translate,
    theme::{ActiveTheme as _, Theme},
    ui::{Glyph, Menu, MenuItem, Priority, PriorityGlyph},
};

pub fn status_label(status: TaskStatusKind) -> SharedString {
    translate(&format!("tasks.status.{}", status.as_str()), None, &[])
}

pub fn priority_label(priority: Option<u8>) -> SharedString {
    let level = PriorityLevel::of(priority);
    translate(&format!("tasks.priority.{}", level.as_str()), None, &[])
}

pub fn priority_mark(priority: Option<u8>) -> Option<Priority> {
    match PriorityLevel::of(priority) {
        PriorityLevel::None => None,
        PriorityLevel::Low => Some(Priority::Low),
        PriorityLevel::Medium => Some(Priority::Medium),
        PriorityLevel::High => Some(Priority::High),
        PriorityLevel::Urgent => Some(Priority::Urgent),
    }
}

pub fn priority_tone(priority: u8, theme: &Theme) -> Hsla {
    let colors = &theme.colors;
    match PriorityLevel::of(Some(priority)) {
        PriorityLevel::Urgent => colors.palette_red,
        PriorityLevel::High => colors.palette_orange,
        PriorityLevel::Medium => colors.palette_yellow,
        PriorityLevel::Low | PriorityLevel::None => colors.palette_blue,
    }
}

pub fn priority_glyph(priority: Option<u8>, cx: &App) -> impl IntoElement + use<> {
    let size = cx.theme().scale.px(14.);
    div().flex_none().size(size).children(
        priority_mark(priority).map(|priority| PriorityGlyph::new(Some(priority)).size(size)),
    )
}

pub fn status_menu(
    current: TaskStatusKind,
    choose: impl Fn(TaskStatusKind, &mut Window, &mut App) + Clone + 'static,
) -> Menu {
    Menu::new().items(TaskStatusKind::ALL.map(|kind| {
        let choose = choose.clone();
        MenuItem::new(status_label(kind), move |window, cx| {
            choose(kind, window, cx)
        })
        .icon(Glyph::drawn(move |_| TaskGlyph::new(kind)))
        .checked(kind == current)
    }))
}

pub fn priority_menu(
    current: Option<u8>,
    choose: impl Fn(Option<u8>, &mut Window, &mut App) + Clone + 'static,
) -> Menu {
    Menu::new().items(MENU_PRIORITIES.map(|priority| {
        let choose = choose.clone();
        MenuItem::new(priority_label(priority), move |window, cx| {
            choose(priority, window, cx)
        })
        .icon(Glyph::drawn(move |cx| priority_glyph(priority, cx)))
        .checked(PriorityLevel::of(priority) == PriorityLevel::of(current))
    }))
}

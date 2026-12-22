mod board;
mod drag;
mod filters;
mod list;
mod pane;
mod quick_add;
mod row;
mod state;
#[cfg(test)]
mod tests;
mod widgets;

use gpui::{App, AppContext as _};

use self::pane::TasksPane;
use crate::shell::{Section, register_section};

pub fn init(cx: &mut App) {
    register_section(Section::Tasks, cx, |context, window, cx| {
        let context = context.clone();
        cx.new(|cx| TasksPane::new(&context, window, cx))
    });
}

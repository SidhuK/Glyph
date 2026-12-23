mod archive_button;
mod card;
mod grid;
mod pane;
mod preview;
mod render;
#[cfg(test)]
mod tests;

use gpui::{App, AppContext as _};

pub use self::grid::{bottom_room, content_width};
use self::pane::{ActivityPane, Collection};
use crate::shell::{Section, register_section};

const COLLECTIONS: [(Section, Collection); 2] = [
    (Section::Inbox, Collection::Inbox),
    (Section::Archive, Collection::Archive),
];

pub fn init(cx: &mut App) {
    archive_button::init(cx);
    for (section, collection) in COLLECTIONS {
        register_section(section, cx, move |context, window, cx| {
            let context = context.clone();
            cx.new(|cx| ActivityPane::new(collection, context, window, cx))
        });
    }
}

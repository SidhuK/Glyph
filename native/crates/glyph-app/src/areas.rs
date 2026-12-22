use gpui::App;

use crate::{
    ai, calendar, canvas, connections, databases, editor, home, palette, preview, settings, shell,
    sidebar, tasks, windows,
};

const AREAS: [fn(&mut App); 13] = [
    sidebar::init,
    editor::init,
    palette::init,
    databases::init,
    tasks::init,
    calendar::init,
    home::init,
    settings::init,
    ai::init,
    connections::init,
    preview::init,
    canvas::init,
    windows::init,
];

pub fn init(cx: &mut App) {
    for area in AREAS {
        area(cx);
    }
    shell::register_plain_notes(cx);
}

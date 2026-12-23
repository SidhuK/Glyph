use gpui::App;

use crate::{
    ai, calendar, canvas, connections, databases, editor, files, folio, home, palette, preview,
    settings, sidebar, tasks, windows,
};

const AREAS: [fn(&mut App); 15] = [
    files::init,
    sidebar::init,
    editor::init,
    palette::init,
    databases::init,
    tasks::init,
    calendar::init,
    folio::init,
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
}

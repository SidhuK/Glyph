use gpui::App;

use crate::{
    activity, ai, calendar, canvas, connections, databases, editor, files, folio, git, home,
    palette, preview, settings, sidebar, tasks, windows,
};

const AREAS: [fn(&mut App); 17] = [
    files::init,
    sidebar::init,
    ai::init,
    editor::init,
    palette::init,
    databases::init,
    tasks::init,
    calendar::init,
    folio::init,
    activity::init,
    home::init,
    settings::init,
    git::init,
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

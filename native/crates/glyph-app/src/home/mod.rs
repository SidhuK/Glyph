mod card;
mod cards;
mod colors;
mod dates;
mod flight;
mod folder;
mod folder_art;
mod folder_shape;
mod ghosts;
mod heading;
mod layout;
mod lines;
mod loading;
mod look;
mod memory;
mod mini_folder;
mod page;
mod render;
mod scene;
mod shelf;
#[cfg(test)]
mod tests;
mod year;

use gpui::{App, AppContext as _};

use self::page::HomePage;
use crate::shell::{Section, register_section};

pub fn init(cx: &mut App) {
    memory::init(cx);
    register_section(Section::AllNotes, cx, |context, window, cx| {
        let context = context.clone();
        cx.new(|cx| HomePage::new(context, window, cx))
    });
}

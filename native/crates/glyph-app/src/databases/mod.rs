mod board;
mod chrome;
mod column_icon;
mod creator;
mod display;
mod lane_icon;
mod name_field;
mod state;
mod table;
mod tag_name;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;
mod view;

use gpui::{App, AppContext as _};

pub use self::display::{option_row, outlined_select};
use self::view::DatabasesView;
use crate::{
    commands::Command,
    shell::{
        DatabaseRequest, Section, register_for_space, register_section, register_section_header,
    },
};

pub fn init(cx: &mut App) {
    state::init(cx);
    register_section(Section::Databases, cx, |context, window, cx| {
        let context = context.clone();
        cx.new(|cx| DatabasesView::new(&context, window, cx))
    });
    register_section_header(
        Section::Databases,
        cx,
        |view: &gpui::Entity<DatabasesView>, cx| view.read(cx).top_bar().clone().into(),
    );
    register_for_space(Command::NewDatabase, cx, |context, _, cx| {
        context.navigation.update(cx, |navigation, cx| {
            navigation.request_database(DatabaseRequest::Create, cx);
        });
    });
}

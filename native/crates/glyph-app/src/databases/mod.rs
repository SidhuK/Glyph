mod board;
mod chrome;
mod column_icon;
mod creator;
mod dates;
mod display;
mod edge_scroll;
mod lane_icon;
mod measure;
mod name_field;
mod state;
mod table;
mod tag_name;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;
mod text_measure;
mod view;

pub(crate) use self::{board::read_picture, dates::app_language, text_measure::text_width};

use gpui::{App, AppContext as _};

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

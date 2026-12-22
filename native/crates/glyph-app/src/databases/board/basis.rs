use glyph_core::{api::DatabaseColumn, dates::DateDisplayFormat};
use gpui::{App, Pixels};

use crate::{
    databases::{display::card_fields, state::ActiveView},
    shell::ShellContext,
    theme::ActiveTheme as _,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Basis {
    pub fields: Vec<&'static str>,
    pub group: Option<DatabaseColumn>,
    pub date_column: Option<DatabaseColumn>,
    pub date_format: DateDisplayFormat,
    pub shows_progress: bool,
    pub text_size: Pixels,
}

impl Basis {
    pub fn of(active: &ActiveView, context: &ShellContext, cx: &App) -> Self {
        let sorted = active.view.sorts.first().map(|sort| &sort.column_id);
        let mut columns = active.columns.iter();
        let ui = &context.settings(cx).ui;
        Self {
            fields: card_fields(&active.view.board_card_fields),
            group: active.group.clone(),
            date_column: columns
                .find(|column| Some(&column.id) == sorted && column.is_date())
                .cloned(),
            date_format: ui.date_display_format,
            shows_progress: ui.show_task_progress_rings,
            text_size: cx.theme().scale.text.sm,
        }
    }
}

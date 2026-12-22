pub mod board;
pub mod changes;
pub mod create;
pub mod date_picker;
pub mod display;
pub mod filters;
pub mod held;
pub mod identity;
pub mod natural_date;
pub mod priority;
pub mod progress_color;
pub mod quick_add;
pub mod records;
pub mod sort;
pub mod status;
#[cfg(test)]
pub(crate) mod test_records;
pub mod title;
pub mod view_state;
pub mod views;

pub use crate::index::checklists::api::{TaskRecord, TaskView};
pub use crate::index::checklists::types::TaskStatusKind;

pub const TASKS_TAB_ID: &str = "__glyph_tasks__";

pub fn checklist_counts(markdown: &str) -> (u32, u32) {
    let items = crate::index::checklists::parse::parse_checklist_items(markdown);
    crate::index::checklists::parse::summarize_items(&items)
}

use std::sync::Arc;

use chrono::NaiveDate;

use super::filters::TaskFilters;
use super::{TaskRecord, TaskView};
use crate::dates::iso_date;
use crate::index::checklists::api::{TaskQueryFilters, TaskQueryRequest};
use crate::index::checklists::commands::tasks_query;
use crate::settings::settings_load_for_window;
use crate::templates::is_in_templates_folder;
use crate::Core;

fn query(
    core: &Core,
    window: &str,
    view: TaskView,
    filters: TaskQueryFilters,
    today: NaiveDate,
) -> Result<Vec<TaskRecord>, String> {
    let root = core.space().root_for_window(window)?;
    tasks_query(
        core,
        window,
        TaskQueryRequest {
            space_path: root.to_string_lossy().into_owned(),
            view,
            filters,
            today: iso_date(today),
        },
    )
}

pub fn tasks_for_view(
    core: &Core,
    window: &str,
    view: TaskView,
    filters: &TaskFilters,
    include_done: bool,
    today: NaiveDate,
) -> Result<Vec<Arc<TaskRecord>>, String> {
    let records = query(core, window, view, filters.to_query(include_done), today)?;
    let templates_folder = settings_load_for_window(core, window).templates.folder;
    Ok(records
        .into_iter()
        .filter(|record| {
            filters.shows_templates()
                || !is_in_templates_folder(&record.note_path, templates_folder.as_deref())
        })
        .map(Arc::new)
        .collect())
}

pub fn tasks_in_notes(
    core: &Core,
    window: &str,
    note_paths: Vec<String>,
    today: NaiveDate,
) -> Result<Vec<Arc<TaskRecord>>, String> {
    if note_paths.is_empty() {
        return Ok(Vec::new());
    }
    let filters = TaskQueryFilters {
        note_paths,
        include_done: true,
        ..Default::default()
    };
    let records = query(core, window, TaskView::All, filters, today)?;
    Ok(records.into_iter().map(Arc::new).collect())
}

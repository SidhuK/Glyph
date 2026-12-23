use chrono::NaiveDate;

use crate::dates::iso_date;
use crate::dates::periods::Period;
use crate::index::checklists::api::{TaskCreateRequest, TaskCreateResult, TaskWriteOutcome};
use crate::index::checklists::commands::tasks_create;
use crate::period_notes::period_note_ensure_with_settings;
use crate::settings::settings_load_for_window;
use crate::Core;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskTarget {
    DailyNote,
    Note(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NewTask {
    pub title: String,
    pub due: Option<NaiveDate>,
    pub priority: Option<u8>,
    pub description: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TaskCreateError {
    #[error("no daily notes folder is set")]
    NoDailyFolder,
    #[error("the note changed since the list loaded")]
    Conflict,
    #[error("{0}")]
    Failed(String),
}

pub fn task_add(
    core: &Core,
    window: &str,
    target: &TaskTarget,
    task: NewTask,
    today: NaiveDate,
) -> Result<TaskCreateResult, TaskCreateError> {
    let note_path = match target {
        TaskTarget::Note(path) => path.clone(),
        TaskTarget::DailyNote => {
            let settings = settings_load_for_window(core, window);
            period_note_ensure_with_settings(core, window, &settings, Period::Day(today))
                .map_err(TaskCreateError::Failed)?
                .ok_or(TaskCreateError::NoDailyFolder)?
        }
    };
    let root = core
        .space()
        .root_for_window(window)
        .map_err(TaskCreateError::Failed)?;
    let request = TaskCreateRequest {
        space_path: root.to_string_lossy().into_owned(),
        note_path,
        title: task.title,
        due: task.due.map(iso_date),
        priority: task.priority,
        description: task.description,
    };
    let result = tasks_create(core, window, request).map_err(TaskCreateError::Failed)?;
    match result.outcome {
        TaskWriteOutcome::Conflict => Err(TaskCreateError::Conflict),
        TaskWriteOutcome::Failed { message } => Err(TaskCreateError::Failed(message)),
        TaskWriteOutcome::Saved { .. } | TaskWriteOutcome::IndexFailed { .. } => Ok(result),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dates::parse_iso_date;
    use crate::settings::space_settings::DAILY_NOTES_FOLDER;
    use crate::settings::{space_setting_write, SettingsScope};
    use crate::tasks::changes::{tasks_apply_changes, TaskChange, TaskWriteError};
    use crate::tasks::filters::TaskFilters;
    use crate::tasks::records::tasks_for_view;
    use crate::tasks::TaskView;
    use crate::test_support::TestCore;

    #[test]
    fn a_task_goes_into_the_daily_note_and_can_be_completed() {
        let core = TestCore::new();
        let root = core.open_space("main");
        let today = parse_iso_date("2026-08-19").unwrap();
        let task = NewTask {
            title: "Water plants".to_string(),
            due: Some(today),
            ..Default::default()
        };
        let add = |task| task_add(&core, "main", &TaskTarget::DailyNote, task, today);
        assert_eq!(add(task.clone()), Err(TaskCreateError::NoDailyFolder));

        let folder = Some("Daily".to_string());
        let scope = SettingsScope::for_window(&core, "main");
        space_setting_write(&core, &DAILY_NOTES_FOLDER, &folder, &scope).unwrap();
        assert_eq!(add(task).unwrap().note_path, "Daily/2026-08-19.md");
        let list = || {
            let filters = TaskFilters::default();
            tasks_for_view(&core, "main", TaskView::Today, &filters, false, today).unwrap()
        };
        let records = list();
        assert_eq!(records.len(), 1);

        let done = TaskChange {
            status: Some("x".to_string()),
            ..TaskChange::of(records[0].clone())
        };
        tasks_apply_changes(&core, "main", std::slice::from_ref(&done), today).unwrap();
        let saved = std::fs::read_to_string(root.join("Daily/2026-08-19.md")).unwrap();
        assert!(saved.contains("- [x] Water plants"), "{saved}");
        assert_eq!(list()[0].completion.as_deref(), Some("2026-08-19"));

        std::fs::write(root.join("Daily/2026-08-19.md"), "changed").unwrap();
        let refused = tasks_apply_changes(&core, "main", &[done], today).unwrap_err();
        assert!(matches!(
            refused,
            TaskWriteError::Conflict | TaskWriteError::Missing
        ));
        let kept = std::fs::read_to_string(root.join("Daily/2026-08-19.md")).unwrap();
        assert_eq!(kept, "changed");
    }
}

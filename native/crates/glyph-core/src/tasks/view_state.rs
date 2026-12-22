use serde::Serialize;
use serde_json::{Map, Value};

use super::display::{TaskDisplay, TaskGroupBy, TaskLayout, TaskOrderBy};
use super::filters::TaskFilters;
use super::priority::is_priority;
use super::TaskStatusKind;
use crate::dates::parse_iso_date;
use crate::Core;

const VIEW_STATE_BY_SPACE: &str = "tasks.viewStateBySpace";
const VIEW_STATE_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TaskViewState {
    version: u32,
    pub filters: TaskFilters,
    pub display: TaskDisplay,
}

impl Default for TaskViewState {
    fn default() -> Self {
        Self {
            version: VIEW_STATE_VERSION,
            filters: TaskFilters::default(),
            display: TaskDisplay::default(),
        }
    }
}

fn unique<T: PartialEq>(values: impl Iterator<Item = T>) -> Vec<T> {
    values.fold(Vec::new(), |mut unique, value| {
        if !unique.contains(&value) {
            unique.push(value);
        }
        unique
    })
}

fn items<'a>(value: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    value
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn texts(value: &Value, key: &str) -> Vec<String> {
    unique(
        items(value, key)
            .filter_map(Value::as_str)
            .filter(|text| !text.trim().is_empty())
            .map(str::to_string),
    )
}

fn is_on(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool) == Some(true)
}

fn iso_day(value: &Value, key: &str) -> Option<String> {
    let text = value.get(key)?.as_str()?;
    parse_iso_date(text).map(|_| text.to_string())
}

fn filters_from(value: &Value) -> TaskFilters {
    let statuses = texts(value, "statuses");
    TaskFilters {
        note_paths: texts(value, "note_paths"),
        folder_prefixes: texts(value, "folder_prefixes"),
        tags: texts(value, "tags"),
        statuses: TaskStatusKind::ALL
            .into_iter()
            .filter(|kind| statuses.iter().any(|status| status == kind.as_str()))
            .collect(),
        priorities: unique(
            items(value, "priorities")
                .filter_map(Value::as_u64)
                .filter_map(|priority| u8::try_from(priority).ok())
                .filter(|priority| is_priority(*priority)),
        ),
        include_no_priority: is_on(value, "include_no_priority"),
        due_before: iso_day(value, "due_before"),
        due_after: iso_day(value, "due_after"),
        due_none: is_on(value, "due_none"),
    }
}

fn display_from(value: &Value) -> TaskDisplay {
    let text = |key: &str| value.get(key).and_then(Value::as_str).unwrap_or_default();
    TaskDisplay {
        group_by: TaskGroupBy::parse(text("groupBy")).unwrap_or_default(),
        order_by: TaskOrderBy::parse(text("orderBy")).unwrap_or_default(),
        show_subtasks: is_on(value, "showSubtasks"),
        include_done: is_on(value, "includeDone"),
        layout: TaskLayout::parse(text("layout")).unwrap_or_default(),
    }
}

fn state_from(value: &Value) -> TaskViewState {
    if value.get("version").and_then(Value::as_u64) != Some(VIEW_STATE_VERSION.into()) {
        return TaskViewState::default();
    }
    TaskViewState {
        version: VIEW_STATE_VERSION,
        filters: value.get("filters").map(filters_from).unwrap_or_default(),
        display: value.get("display").map(display_from).unwrap_or_default(),
    }
}

pub fn task_view_state(core: &Core, space_path: &str) -> TaskViewState {
    core.settings()
        .get(VIEW_STATE_BY_SPACE)
        .and_then(|states| states.get(space_path).map(state_from))
        .unwrap_or_default()
}

pub fn task_view_state_save(
    core: &Core,
    space_path: &str,
    state: &TaskViewState,
) -> Result<(), String> {
    let state = serde_json::to_value(state).map_err(|error| error.to_string())?;
    core.settings().update(|entries| {
        let mut states = match entries.remove(VIEW_STATE_BY_SPACE) {
            Some(Value::Object(states)) => states,
            _ => Map::new(),
        };
        states.insert(space_path.to_string(), state);
        entries.insert(VIEW_STATE_BY_SPACE.to_string(), Value::Object(states));
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::test_support::TestCore;

    #[test]
    fn invalid_saved_values_fall_back_one_by_one() {
        let core = TestCore::new();
        core.store(
            VIEW_STATE_BY_SPACE,
            json!({
                "/notes": {
                    "version": 1,
                    "filters": {
                        "tags": ["a", "a", " ", 4],
                        "statuses": ["done", "todo", "odd"],
                        "priorities": [4, 9, 4, "1"],
                        "due_before": "2026-02-30",
                        "due_after": "2026-02-03",
                    },
                    "display": { "groupBy": "tag", "orderBy": "size", "layout": "board" },
                },
                "/old": { "version": 0, "display": { "groupBy": "tag" } },
            }),
        );
        let state = task_view_state(&core, "/notes");
        assert_eq!(state.filters.tags, ["a"]);
        assert_eq!(
            state.filters.statuses,
            [TaskStatusKind::Todo, TaskStatusKind::Done]
        );
        assert_eq!(state.filters.priorities, [4]);
        assert_eq!(state.filters.due_before, None);
        assert_eq!(state.filters.due_after.as_deref(), Some("2026-02-03"));
        assert_eq!(state.display.group_by, TaskGroupBy::Tag);
        assert_eq!(state.display.order_by, TaskOrderBy::Note);
        assert_eq!(state.display.layout, TaskLayout::Board);
        assert_eq!(task_view_state(&core, "/old"), TaskViewState::default());
    }

    #[test]
    fn saving_keeps_the_other_spaces() {
        let core = TestCore::new();
        let mut state = TaskViewState::default();
        state.display.include_done = true;
        task_view_state_save(&core, "/a", &state).unwrap();
        task_view_state_save(&core, "/b", &TaskViewState::default()).unwrap();
        assert_eq!(task_view_state(&core, "/a"), state);
        assert_eq!(
            core.settings().get(VIEW_STATE_BY_SPACE).unwrap()["/a"]["display"],
            json!({
                "groupBy": "note",
                "orderBy": "note",
                "showSubtasks": false,
                "includeDone": true,
                "layout": "list",
            })
        );
    }
}

use std::collections::HashSet;

use super::tone::TextColor;
use crate::{text_order::compare_natural, utils::spaced_words};

#[derive(Debug, PartialEq, Eq)]
pub struct WorkflowOption {
    pub id: &'static str,
    pub label: &'static str,
    pub color: Option<TextColor>,
    aliases: &'static [&'static str],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkflowChoice {
    pub id: String,
    pub label: String,
    pub custom: bool,
}

#[derive(Debug)]
pub struct WorkflowSet(&'static [WorkflowOption]);

pub const STATUS: WorkflowSet = WorkflowSet(&[
    WorkflowOption {
        id: "backlog",
        label: "Backlog",
        color: Some(TextColor::Gray),
        aliases: &["backlog", "icebox", "later", "someday"],
    },
    WorkflowOption {
        id: "todo",
        label: "Todo",
        color: Some(TextColor::Gray),
        aliases: &["todo", "to do", "not started", "open", "new", "unstarted"],
    },
    WorkflowOption {
        id: "in_progress",
        label: "In progress",
        color: Some(TextColor::Blue),
        aliases: &["in progress", "progress", "doing", "wip", "active"],
    },
    WorkflowOption {
        id: "in_review",
        label: "In review",
        color: Some(TextColor::Yellow),
        aliases: &["in review", "review", "reviewing"],
    },
    WorkflowOption {
        id: "blocked",
        label: "Blocked",
        color: Some(TextColor::Red),
        aliases: &["blocked", "stuck"],
    },
    WorkflowOption {
        id: "waiting",
        label: "Waiting",
        color: Some(TextColor::Orange),
        aliases: &[
            "waiting",
            "pending",
            "submitted",
            "sent",
            "requested",
            "paused",
            "pause",
            "on hold",
            "hold",
            "deferred",
            "awaiting",
            "awaiting approval",
            "waiting for approval",
            "waiting for customer",
            "waiting for support",
        ],
    },
    WorkflowOption {
        id: "done",
        label: "Done",
        color: Some(TextColor::Green),
        aliases: &[
            "done",
            "finished",
            "complete",
            "completed",
            "resolved",
            "closed",
            "success",
            "successful",
            "approved",
            "published",
            "won",
        ],
    },
    WorkflowOption {
        id: "canceled",
        label: "Canceled",
        color: Some(TextColor::Red),
        aliases: &[
            "canceled",
            "cancelled",
            "rejected",
            "failed",
            "failure",
            "error",
            "expired",
            "wont do",
            "won't do",
            "wont fix",
            "won't fix",
            "duplicate",
            "could not reproduce",
            "lost",
        ],
    },
    WorkflowOption {
        id: "archived",
        label: "Archived",
        color: Some(TextColor::Gray),
        aliases: &["archived", "archive"],
    },
]);

pub const PRIORITY: WorkflowSet = WorkflowSet(&[
    WorkflowOption {
        id: "no",
        label: "No",
        color: None,
        aliases: &["no", "none", "false"],
    },
    WorkflowOption {
        id: "low",
        label: "Low",
        color: Some(TextColor::Blue),
        aliases: &["low"],
    },
    WorkflowOption {
        id: "medium",
        label: "Medium",
        color: Some(TextColor::Yellow),
        aliases: &["medium", "med"],
    },
    WorkflowOption {
        id: "high",
        label: "High",
        color: Some(TextColor::Orange),
        aliases: &["high"],
    },
    WorkflowOption {
        id: "urgent",
        label: "Urgent",
        color: Some(TextColor::Red),
        aliases: &["urgent"],
    },
]);

pub const DEFAULT_STATUS_VALUE: &str = "Not started";
pub const DEFAULT_PRIORITY_VALUE: &str = "No";

impl WorkflowSet {
    pub fn rank(&self, value: &str) -> Option<usize> {
        let normalized = spaced_words(value);
        self.0
            .iter()
            .position(|option| option.aliases.contains(&normalized.as_str()))
    }

    pub fn option(&self, value: &str) -> Option<&'static WorkflowOption> {
        self.rank(value).map(|rank| &self.0[rank])
    }

    pub fn label<'a>(&self, value: &'a str) -> &'a str {
        self.option(value)
            .map_or_else(|| value.trim(), |option| option.label)
    }

    pub fn key(&self, value: &str) -> Option<String> {
        if let Some(option) = self.option(value) {
            return Some(option.id.to_string());
        }
        let key = spaced_words(value).replace(' ', "_");
        (!key.is_empty()).then_some(key)
    }

    pub fn choices<'a>(&self, values: impl IntoIterator<Item = &'a str>) -> Vec<WorkflowChoice> {
        let mut choices: Vec<WorkflowChoice> = self
            .0
            .iter()
            .map(|option| WorkflowChoice {
                id: option.id.to_string(),
                label: option.label.to_string(),
                custom: false,
            })
            .collect();
        let mut seen: HashSet<String> = choices.iter().map(|choice| choice.id.clone()).collect();
        let mut custom: Vec<WorkflowChoice> = values
            .into_iter()
            .filter_map(|value| {
                let id = self.key(value)?;
                seen.insert(id.clone()).then(|| WorkflowChoice {
                    id,
                    label: value.trim().to_string(),
                    custom: true,
                })
            })
            .collect();
        custom.sort_by(|left, right| compare_natural(&left.label, &right.label));
        choices.extend(custom);
        choices
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aliases_resolve_to_one_option() {
        for value in ["in_progress", "In-Progress", "doing", " WIP "] {
            assert_eq!(STATUS.label(value), "In progress", "{value}");
        }
        assert_eq!(STATUS.label(DEFAULT_STATUS_VALUE), "Todo");
        assert_eq!(STATUS.label(" My status "), "My status");
        assert_eq!(STATUS.key("My status").as_deref(), Some("my_status"));
        assert_eq!(STATUS.key("  "), None);
        assert!(PRIORITY.rank("urgent") > PRIORITY.rank("med"));
        assert_eq!(PRIORITY.rank("critical"), None);
    }

    #[test]
    fn custom_values_follow_the_built_in_ones() {
        let labels: Vec<String> = PRIORITY
            .choices(["P10", "high", "p2", "P2", " "])
            .into_iter()
            .map(|choice| choice.label)
            .collect();
        assert_eq!(
            labels,
            ["No", "Low", "Medium", "High", "Urgent", "p2", "P10"]
        );
    }
}

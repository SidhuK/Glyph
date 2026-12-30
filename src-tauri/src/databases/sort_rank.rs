//! Workflow ranks for status and priority sorting. These mirror the frontend's
//! `STATUS_OPTIONS` aliases and `STATUS_PICKER_ORDER` (src/lib/statusProperties.ts) and
//! `PRIORITY_OPTIONS` / `priorityRank` (src/lib/priorityProperties.ts); keep them in step.

/// Status ids in workflow order, each with the aliases that map to it.
const STATUS_RANKS: &[&[&str]] = &[
    &["backlog", "icebox", "later", "someday"],
    &["todo", "to do", "not started", "open", "new", "unstarted"],
    &["in progress", "progress", "doing", "wip", "active"],
    &["in review", "review", "reviewing"],
    &["blocked", "stuck"],
    &[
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
    &[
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
    &[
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
    &["archived", "archive"],
];

/// Priority ids from least to most urgent, each with its aliases.
const PRIORITY_RANKS: &[&[&str]] = &[
    &["no", "none", "false"],
    &["low"],
    &["medium", "med"],
    &["high"],
    &["urgent"],
];

/// Lowercases, turns `_`/`-` runs into spaces and collapses whitespace, like the frontend.
fn normalize_option_text(value: &str) -> String {
    value
        .to_lowercase()
        .replace(['_', '-'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn rank_in(ranks: &[&[&str]], value: &str) -> Option<usize> {
    let normalized = normalize_option_text(value);
    if normalized.is_empty() {
        return None;
    }
    ranks
        .iter()
        .position(|aliases| aliases.contains(&normalized.as_str()))
}

/// Workflow rank of a status value; `None` for blank or custom values.
pub(super) fn status_rank(value: &str) -> Option<usize> {
    rank_in(STATUS_RANKS, value)
}

pub(super) fn status_id(value: &str) -> Option<String> {
    status_rank(value).map(|rank| STATUS_RANKS[rank][0].replace(' ', "_"))
}

/// Urgency rank of a priority value (no = 0 … urgent = 4); `None` for blank or custom values.
pub(super) fn priority_rank(value: &str) -> Option<usize> {
    rank_in(PRIORITY_RANKS, value)
}

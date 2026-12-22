use std::collections::HashMap;

use super::{PaletteResult, PaletteResultKind};
use crate::rel_path::{display_name_from_path, is_markdown_path};
use crate::ui_text::UiText;
use crate::workspace::tabs::TabId;

const NOTE_ACTION_IDS: [&str; 5] = [
    "move-active-file",
    "toggle-pin-active-file",
    "copy-note-markdown",
    "duplicate-current-note",
    "export-note-docx",
];
const CREATE_COMMAND_IDS: [&str; 3] = ["new-note", "open-daily-note", "create-from-template"];
const NOTE_ACTION_LIMIT: usize = 4;
const RECENT_NOTE_LIMIT: usize = 6;
const RECENT_NOTE_LIMIT_BESIDE_NOTE_ACTIONS: usize = 4;

fn commands(candidates: &[PaletteResult], ids: &[&str], group: &str) -> Vec<PaletteResult> {
    ids.iter()
        .filter_map(|id| {
            let id = format!("command:{id}");
            candidates.iter().find(|candidate| candidate.id == id)
        })
        .map(|candidate| PaletteResult {
            group: Some(group.to_string()),
            ..candidate.clone()
        })
        .collect()
}

pub(super) fn resting_results(
    candidates: &[PaletteResult],
    active_path: Option<&str>,
    open_tabs: &HashMap<String, TabId>,
    text: &dyn UiText,
) -> Vec<PaletteResult> {
    let mut results = active_path
        .filter(|path| is_markdown_path(path))
        .map(|path| commands(candidates, &NOTE_ACTION_IDS, display_name_from_path(path)))
        .unwrap_or_default();
    results.truncate(NOTE_ACTION_LIMIT);
    let recent_limit = if results.is_empty() {
        RECENT_NOTE_LIMIT
    } else {
        RECENT_NOTE_LIMIT_BESIDE_NOTE_ACTIONS
    };
    let recent = candidates
        .iter()
        .filter(|candidate| candidate.kind == PaletteResultKind::Note)
        .take(recent_limit)
        .map(|note| PaletteResult {
            open_tab: note
                .preview_path
                .as_ref()
                .and_then(|path| open_tabs.get(path))
                .copied(),
            ..note.clone()
        });
    results.extend(recent);
    let create = text.text("shell:commandPalette.groups.create", &[]);
    results.extend(commands(candidates, &CREATE_COMMAND_IDS, &create));
    results
}

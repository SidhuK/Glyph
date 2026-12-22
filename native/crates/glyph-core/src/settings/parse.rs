use serde_json::Value;

use crate::rel_path::{normalize_rel_path, validate_rel_folder_path};

const MAX_FONT_FAMILY_LENGTH: usize = 80;
pub const MAX_SIDEBAR_FOLDER_TABS: usize = 3;

pub(super) fn boolean(value: &Value) -> Option<bool> {
    value.as_bool()
}

pub(super) fn rounded_between(value: &Value, min: u32, max: u32) -> Option<u32> {
    value
        .as_f64()
        .filter(|number| number.is_finite())
        .map(|number| (number + 0.5).floor().clamp(min.into(), max.into()) as u32)
}

pub(super) fn font_family(value: &Value) -> Option<String> {
    let trimmed = value.as_str()?.trim();
    let mut length = 0;
    let family: String = trimmed
        .chars()
        .take_while(|letter| {
            length += letter.len_utf16();
            length <= MAX_FONT_FAMILY_LENGTH
        })
        .collect();
    (!family.is_empty()).then_some(family)
}

pub(super) fn rel_path(value: &Value) -> Option<String> {
    Some(normalize_rel_path(value.as_str()?)).filter(|path| !path.is_empty())
}

pub(super) fn optional_rel_path(value: &Value) -> Option<Option<String>> {
    rel_path(value).map(Some)
}

pub(super) fn folder_tabs(value: &Value) -> Option<Vec<String>> {
    let mut tabs: Vec<String> = Vec::new();
    for path in value.as_array()?.iter().filter_map(rel_path) {
        if tabs.contains(&path) || validate_rel_folder_path(&path).is_err() {
            continue;
        }
        tabs.push(path);
        if tabs.len() == MAX_SIDEBAR_FOLDER_TABS {
            break;
        }
    }
    Some(tabs)
}

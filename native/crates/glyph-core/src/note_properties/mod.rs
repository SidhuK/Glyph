mod tag_icon_aliases;
pub mod tag_icons;
pub mod tags;
pub mod tone;
pub mod workflow;

use crate::notes::types::NoteProperty;

use workflow::{DEFAULT_PRIORITY_VALUE, DEFAULT_STATUS_VALUE};

pub fn property_label(key: &str) -> String {
    let mut label = String::with_capacity(key.len());
    let mut in_word = false;
    let mut in_separator = false;
    for letter in key.chars() {
        let is_separator = matches!(letter, '_' | '-');
        if is_separator {
            if !in_separator {
                label.push(' ');
            }
        } else if letter.is_ascii_alphanumeric() && !in_word {
            label.push(letter.to_ascii_uppercase());
        } else {
            label.push(letter);
        }
        in_separator = is_separator;
        in_word = letter.is_ascii_alphanumeric();
    }
    label
}

impl NoteProperty {
    pub fn empty() -> Self {
        Self {
            key: String::new(),
            kind: "text".to_string(),
            value_text: Some(String::new()),
            value_bool: None,
            value_list: Vec::new(),
        }
    }

    pub fn normalized_for_kind(mut self) -> Self {
        let text = self.value_text.as_deref().unwrap_or_default().trim();
        match self.kind.as_str() {
            "checkbox" => {
                self.value_bool = self
                    .value_bool
                    .or_else(|| Some(text.eq_ignore_ascii_case("true")));
            }
            "tags" if self.value_list.is_empty() => {
                self.value_list = text
                    .split(',')
                    .map(str::trim)
                    .filter(|item| !item.is_empty())
                    .map(str::to_string)
                    .collect();
            }
            "tags" => {}
            "status" => self.keep_only_text(DEFAULT_STATUS_VALUE),
            "priority" => self.keep_only_text(DEFAULT_PRIORITY_VALUE),
            _ if self.value_text.is_none() => {
                self.value_text = Some(if self.value_list.is_empty() {
                    self.value_bool
                        .map(|value| value.to_string())
                        .unwrap_or_default()
                } else {
                    self.value_list.join(", ")
                });
            }
            _ => {}
        }
        self
    }

    fn keep_only_text(&mut self, default: &str) {
        let text = self
            .value_text
            .take()
            .map(|text| text.trim().to_string())
            .filter(|text| !text.is_empty())
            .or_else(|| self.value_list.first().cloned())
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| default.to_string());
        self.value_text = Some(text);
        self.value_bool = None;
        self.value_list.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_read_as_title_case() {
        assert_eq!(property_label("completed_on"), "Completed On");
        assert_eq!(property_label("due--date v2"), "Due Date V2");
        assert_eq!(property_label(""), "");
    }

    #[test]
    fn changing_the_kind_carries_the_value_over() {
        let property = |kind: &str, text: Option<&str>, list: &[&str]| {
            NoteProperty {
                key: "k".to_string(),
                kind: kind.to_string(),
                value_text: text.map(str::to_string),
                value_bool: None,
                value_list: list.iter().map(|item| item.to_string()).collect(),
            }
            .normalized_for_kind()
        };
        assert_eq!(
            property("checkbox", Some(" True "), &[]).value_bool,
            Some(true)
        );
        assert_eq!(property("tags", Some("a, ,b"), &[]).value_list, ["a", "b"]);
        assert_eq!(
            property("status", None, &["Doing", "x"])
                .value_text
                .as_deref(),
            Some("Doing")
        );
        assert_eq!(
            property("priority", Some(" "), &[]).value_text.as_deref(),
            Some("No")
        );
        assert_eq!(
            property("text", None, &["a", "b"]).value_text.as_deref(),
            Some("a, b")
        );
    }
}

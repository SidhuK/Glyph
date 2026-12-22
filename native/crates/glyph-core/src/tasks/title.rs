use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::TaskRecord;
use crate::note_properties::tags::{inline_tag_pattern, is_hex_color_code};
use crate::rel_path::display_name_from_path;

static SPANS: LazyLock<Vec<(fancy_regex::Regex, &'static str)>> = LazyLock::new(|| {
    [
        (r"!?\[([^\]]*)\]\([^)]*\)", "$1"),
        (r"\[\[[^\]|]+\|([^\]]+)\]\]", "$1"),
        (r"\[\[([^\]]+)\]\]", "$1"),
        (r"(\*\*|__)(?=\S)(.+?)(?<=\S)\1", "$2"),
        (r"(?<![\w*])\*(?=\S)(.+?)(?<=\S)\*(?!\w)", "$1"),
        (r"(?<!\w)_(?=\S)(.+?)(?<=\S)_(?!\w)", "$1"),
        (r"~~(?=\S)(.+?)(?<=\S)~~", "$1"),
    ]
    .map(|(pattern, replacement)| {
        let pattern = fancy_regex::Regex::new(pattern).expect("inline span pattern is valid");
        (pattern, replacement)
    })
    .to_vec()
});

static CODE_SPAN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"`([^`]+)`").expect("code span pattern is valid"));

fn outside_code(
    text: &str,
    code: impl Fn(&Captures) -> String,
    plain: impl Fn(&str) -> String,
) -> String {
    let mut result = String::with_capacity(text.len());
    let mut cursor = 0;
    for found in CODE_SPAN.captures_iter(text) {
        let Some(span) = found.get(0) else { break };
        result.push_str(&plain(&text[cursor..span.start()]));
        result.push_str(&code(&found));
        cursor = span.end();
    }
    result.push_str(&plain(&text[cursor..]));
    result
}

fn strip_spans(text: &str) -> String {
    SPANS
        .iter()
        .fold(text.to_string(), |text, (pattern, replacement)| {
            pattern.replace_all(&text, *replacement).into_owned()
        })
}

pub fn strip_inline_markdown(text: &str) -> String {
    outside_code(text, |code| code[1].to_string(), strip_spans)
}

fn without_tags(title: &str) -> String {
    outside_code(
        title,
        |code| code[0].to_string(),
        |text| {
            inline_tag_pattern()
                .replace_all(text, |found: &Captures| {
                    let kept = if is_hex_color_code(&found[2]) { 0 } else { 1 };
                    found[kept].to_string()
                })
                .into_owned()
        },
    )
}

pub fn note_path_label(note_path: &str) -> &str {
    let stem_length = note_path.len().saturating_sub(3);
    match note_path.get(stem_length..) {
        Some(extension) if extension.eq_ignore_ascii_case(".md") => &note_path[..stem_length],
        _ => note_path,
    }
}

impl TaskRecord {
    pub fn display_title(&self) -> String {
        strip_inline_markdown(&without_tags(&self.title))
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn display_note_title(&self) -> &str {
        if self.note_title.is_empty() {
            display_name_from_path(&self.note_path)
        } else {
            &self.note_title
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tasks::test_records::task;

    #[test]
    fn titles_read_as_plain_text() {
        for (title, expected) in [
            (
                "Call **Ana** about _the_ plan #work",
                "Call Ana about the plan",
            ),
            (
                "See [[Notes/Plan|the plan]] and [[Other]]",
                "See the plan and Other",
            ),
            ("Read [docs](https://x.y) ~~now~~", "Read docs now"),
            (
                "Keep `#tag **x**` and snake_case_name",
                "Keep #tag **x** and snake_case_name",
            ),
            ("Color #ff0011 #red", "Color #ff0011"),
            ("2 * 3 * 4", "2 * 3 * 4"),
        ] {
            assert_eq!(task("a.md", 0, title).display_title(), expected);
        }
    }

    #[test]
    fn note_labels_drop_the_extension() {
        assert_eq!(note_path_label("a/Plan.MD"), "a/Plan");
        assert_eq!(note_path_label("é"), "é");
        assert_eq!(task("a/Plan.md", 0, "").display_note_title(), "Plan");
    }
}

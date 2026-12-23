use std::sync::LazyLock;

use regex::Regex;

use super::preview::inline_markdown_text;

const MAX_LINE_CHARS: usize = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewLineKind {
    Heading,
    Quote,
    Task { is_checked: bool },
    List,
    Code,
    Body,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewLine {
    pub kind: PreviewLineKind,
    pub text: String,
}

fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("preview pattern compiles")
}

static TABLE_SEPARATOR_ROW: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^\|?\s*:?-{3,}:?\s*(?:\|\s*:?-{3,}:?\s*)*\|?$"));
static HORIZONTAL_RULE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(?:[-*_]\s*){3,}$"));
static STANDALONE_HTML_TAG: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)^</?[a-z][\w-]*(?:\s[^>]*)?/?>$"));
static CALLOUT_MARKER: LazyLock<Regex> = LazyLock::new(|| pattern(r"^\[![\w-]+\][+-]?\s*"));
static MARKDOWN_ESCAPE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"\\([\\`*_{}\[\]()#+\-.!|<>~])"));
static HEADING: LazyLock<Regex> = LazyLock::new(|| pattern(r"^#{1,6}\s+(.*)$"));
static QUOTE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^>+\s?(.*)$"));
static TASK: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^(?:(?:[-*+]|\d+[.)])\s+)?\\?\[([ xX/-])\\?\]\s+(.*)$"));
static LIST: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(?:[-*+]|\d+\.)\s+(.*)$"));

fn table_row_text(line: &str) -> String {
    let inner = line.strip_prefix('|').unwrap_or(line);
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    let cells: Vec<&str> = inner
        .split('|')
        .map(str::trim)
        .filter(|cell| !cell.is_empty())
        .collect();
    cells.join(" · ")
}

fn text_line(line: &str) -> Option<(PreviewLineKind, String)> {
    if STANDALONE_HTML_TAG.is_match(line) || HORIZONTAL_RULE.is_match(line) {
        return None;
    }
    if line.starts_with('|') {
        let is_separator = TABLE_SEPARATOR_ROW.is_match(line);
        return (!is_separator).then(|| (PreviewLineKind::Body, table_row_text(line)));
    }
    if let Some(heading) = HEADING.captures(line) {
        return Some((PreviewLineKind::Heading, heading[1].to_string()));
    }
    if let Some(quote) = QUOTE.captures(line) {
        let text = CALLOUT_MARKER.replace(&quote[1], "").into_owned();
        return Some((PreviewLineKind::Quote, text));
    }
    if let Some(task) = TASK.captures(line) {
        let is_checked = task[1].eq_ignore_ascii_case("x");
        return Some((PreviewLineKind::Task { is_checked }, task[2].to_string()));
    }
    if let Some(item) = LIST.captures(line) {
        return Some((PreviewLineKind::List, item[1].to_string()));
    }
    Some((PreviewLineKind::Body, line.to_string()))
}

pub fn preview_lines(preview: &str) -> Vec<PreviewLine> {
    let mut parsed = Vec::new();
    let mut is_in_fence = false;
    let mut is_in_comment = false;
    for line in preview.split(['\n', '\r']).map(str::trim) {
        if line.is_empty() {
            continue;
        }
        if is_in_comment {
            is_in_comment = !line.contains("-->");
            continue;
        }
        if line.starts_with("```") {
            is_in_fence = !is_in_fence;
            continue;
        }
        let entry = if is_in_fence {
            Some((PreviewLineKind::Code, line.to_string()))
        } else if line.starts_with("<!--") {
            is_in_comment = !line.contains("-->");
            None
        } else {
            text_line(line)
        };
        if let Some((kind, markdown)) = entry {
            let text = inline_markdown_text(&MARKDOWN_ESCAPE.replace_all(&markdown, "$1"));
            let text: String = text.chars().take(MAX_LINE_CHARS).collect();
            if !text.is_empty() {
                parsed.push(PreviewLine { kind, text });
            }
        }
    }
    parsed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_each_kind_of_line() {
        let lines = preview_lines(
            "# Plan\r\n> [!note] Read **this**\n- [x] Done\n- [ ] Open\n1. First\n| a | b |\n|---|---|\n---\n<br>\n<!-- hidden\nstill hidden -->\n```\ncode\n```\nBody \\*text\\*",
        );
        let kinds: Vec<(PreviewLineKind, &str)> = lines
            .iter()
            .map(|line| (line.kind, line.text.as_str()))
            .collect();
        assert_eq!(
            kinds,
            [
                (PreviewLineKind::Heading, "Plan"),
                (PreviewLineKind::Quote, "Read this"),
                (PreviewLineKind::Task { is_checked: true }, "Done"),
                (PreviewLineKind::Task { is_checked: false }, "Open"),
                (PreviewLineKind::List, "First"),
                (PreviewLineKind::Body, "a · b"),
                (PreviewLineKind::Code, "code"),
                (PreviewLineKind::Body, "text"),
            ]
            .map(|(kind, text)| (kind, if text == "text" { "Body text" } else { text }))
        );
    }

    #[test]
    fn a_line_without_an_end_is_cut() {
        let lines = preview_lines(&"word ".repeat(300_000));
        assert_eq!(lines[0].text.len(), MAX_LINE_CHARS);
    }

    #[test]
    fn brackets_in_code_are_not_the_start_of_a_link() {
        let lines = preview_lines("- [ ] Link by typing `[[`, like [[My First Note]] or [[A|b]]");
        assert_eq!(lines[0].text, "Link by typing [[, like My First Note or b");
    }
}

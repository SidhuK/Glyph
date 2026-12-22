use std::sync::LazyLock;

use glyph_core::{
    note_text::{
        headings::{NoteHeading, NoteStats, note_headings},
        wiki_link::{WikiLink, wiki_link_spans},
    },
    rel_path::normalize_rel_path,
};
use regex::Regex;

static FENCE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^\s*(`{3,}|~{3,})(.*)$"));
static TASK: LazyLock<Regex> = LazyLock::new(|| pattern(r"^\s*(?:[-*+]|\d{1,9}[.)]) \[([ xX])\] "));
static LINK: LazyLock<Regex> =
    LazyLock::new(|| pattern(r#"\[([^\]\n]+)\]\(((?:\\.|[^)\\\n])*?)(?:\s+"[^"\n]*")?\)"#));
const OUTSIDE: [&str; 5] = ["#", "http://", "https://", "mailto:", "tel:"];

fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("note info pattern compiles")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkedKind {
    Wiki,
    Markdown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedNote {
    pub target: String,
    pub label: String,
    pub kind: LinkedKind,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TaskCount {
    pub completed: u32,
    pub total: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextFacts {
    pub stats: NoteStats,
    pub tasks: TaskCount,
    pub bytes: usize,
    pub headings: Vec<NoteHeading>,
    pub linked: Vec<LinkedNote>,
}

impl TextFacts {
    pub fn of(markdown: &str, body: &str, path: &str) -> Self {
        Self {
            stats: NoteStats {
                lines: markdown.lines().count(),
                ..NoteStats::of(markdown, body)
            },
            tasks: tasks_in(body),
            bytes: markdown.len(),
            headings: note_headings(body),
            linked: linked_notes(markdown, path),
        }
    }
}

fn tasks_in(body: &str) -> TaskCount {
    let mut count = TaskCount::default();
    let mut open: Option<String> = None;
    for line in body.lines() {
        if let Some(fence) = FENCE.captures(line) {
            let mark = &fence[1];
            let closes = open.as_ref().is_some_and(|open| {
                mark.starts_with(&open[..1])
                    && mark.len() >= open.len()
                    && fence[2].trim().is_empty()
            });
            if closes {
                open = None;
            } else if open.is_none() {
                open = Some(mark.to_owned());
            }
        } else if open.is_none()
            && let Some(task) = TASK.captures(line)
        {
            count.total += 1;
            count.completed += u32::from(&task[1] != " ");
        }
    }
    count
}

pub fn note_label(path: &str) -> String {
    let name = path.split('/').rfind(|part| !part.is_empty());
    let name = name.unwrap_or(path);
    name.strip_suffix(".md").unwrap_or(name).to_owned()
}

fn label_or_name(label: Option<&str>, path: &str) -> String {
    match label.map(str::trim).filter(|label| !label.is_empty()) {
        Some(label) => label.to_owned(),
        None => note_label(path),
    }
}

fn keep(found: &mut Vec<LinkedNote>, link: LinkedNote) {
    match found.iter_mut().find(|held| held.target == link.target) {
        Some(held) if held.label == held.target => *held = link,
        Some(_) => {}
        None => found.push(link),
    }
}

pub fn linked_notes(markdown: &str, path: &str) -> Vec<LinkedNote> {
    let mut found = Vec::new();
    for link in wiki_link_spans(markdown).filter_map(|(_, raw)| WikiLink::parse(raw)) {
        let label = label_or_name(link.alias.as_deref(), &link.target);
        let (target, kind) = (link.target, LinkedKind::Wiki);
        keep(
            &mut found,
            LinkedNote {
                target,
                label,
                kind,
            },
        );
    }
    for link in LINK.captures_iter(markdown) {
        let href = link[2].trim().replace("\\(", "(").replace("\\)", ")");
        if OUTSIDE.iter().any(|start| href.starts_with(start)) {
            continue;
        }
        let target = href.split(['#', '?']).next().unwrap_or_default().trim();
        if target.is_empty() {
            continue;
        }
        let label = label_or_name(Some(&link[1]), target);
        let (target, kind) = (target.to_owned(), LinkedKind::Markdown);
        keep(
            &mut found,
            LinkedNote {
                target,
                label,
                kind,
            },
        );
    }
    let here = normalize_rel_path(path);
    found.retain(|link| {
        let target = normalize_rel_path(&link.target);
        !target.is_empty() && target != here
    });
    found
}

pub fn file_size(bytes: usize) -> String {
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024. && unit < 4 {
        size /= 1024.;
        unit += 1;
    }
    let digits = match unit {
        0 => 0,
        _ if size >= 100. => 0,
        _ if size >= 10. => 1,
        _ => 2,
    };
    let number = format!("{size:.digits$}");
    let number = match digits {
        0 => number.as_str(),
        _ => number.trim_end_matches('0').trim_end_matches('.'),
    };
    format!("{number} {}", ["B", "KB", "MB", "GB", "TB"][unit])
}

pub fn grouped(number: usize) -> String {
    let digits = number.to_string();
    let mut shown = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            shown.push(',');
        }
        shown.push(digit);
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tasks_in_code_are_not_counted() {
        let body = "- [ ] a\n1. [x] b\n```\n- [ ] no\n~~~\n```\n  * [X] c\n-[ ] no\n";
        let expected = TaskCount {
            completed: 2,
            total: 3,
        };
        assert_eq!(tasks_in(body), expected);
    }

    #[test]
    fn links_to_other_notes_are_listed_once() {
        let text =
            "[[A/B|Bee]] [[A/B]] ![[Here]] [see](x/y.md#part) [w](https://a.b) [t](z.md \"q\")";
        let found = linked_notes(text, "Here");
        let shown: Vec<_> = found
            .iter()
            .map(|link| (link.target.as_str(), link.label.as_str()))
            .collect();
        assert_eq!(shown, [("A/B", "Bee"), ("x/y.md", "see"), ("z.md", "t")]);
    }

    #[test]
    fn sizes_and_counts_are_short() {
        assert_eq!(file_size(512), "512 B");
        assert_eq!(file_size(1536), "1.5 KB");
        assert_eq!(file_size(20 * 1024 * 1024 + 80_000), "20.1 MB");
        assert_eq!(grouped(1_234_567), "1,234,567");
        assert_eq!(grouped(12), "12");
    }
}

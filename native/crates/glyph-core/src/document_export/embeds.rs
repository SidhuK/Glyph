use std::{
    collections::{HashMap, HashSet},
    ops::Range,
    sync::LazyLock,
};

use regex::Regex;

use crate::note_text::code_fence::CodeFenceTracker;

static TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)<(/?)(div|svg|script|style)\b(?:"[^"]*"|'[^']*'|[^'">])*>"#)
        .expect("embed tag pattern is valid")
});
static BLOCK_START: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?im)^ {0,3}<(div|svg|script|style)\b").expect("embed start pattern is valid")
});

struct Run {
    range: Range<usize>,
    html: String,
}

fn closing_tag(text: &str, name: &str, from: usize) -> Option<usize> {
    let mut tags = TAG.captures_iter(&text[from..]);
    tags.find_map(|tag| {
        let closes = !tag[1].is_empty() && tag[2].eq_ignore_ascii_case(name);
        closes.then(|| tag.get(0).map(|tag| from + tag.end()))?
    })
}

fn element_ends(text: &str) -> HashMap<usize, usize> {
    let mut found = HashMap::new();
    let mut open: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
    let mut unclosed = HashSet::new();
    let mut from = 0;
    while let Some(tag) = TAG.captures_at(text, from) {
        let Some(whole) = tag.get(0) else { break };
        from = whole.end();
        let name = tag[2].to_ascii_lowercase();
        let is_closing = !tag[1].is_empty();
        if name == "script" || name == "style" {
            if is_closing || unclosed.contains(&name) {
                continue;
            }
            match closing_tag(text, &name, from) {
                Some(end) => {
                    found.insert(whole.start(), end);
                    from = end;
                }
                None => {
                    unclosed.insert(name);
                }
            }
            continue;
        }
        let nested = &mut open[usize::from(name == "svg")];
        let start = if is_closing {
            nested.pop()
        } else if whole.as_str().trim_end_matches('>').ends_with('/') {
            Some(whole.start())
        } else {
            nested.push(whole.start());
            None
        };
        if let Some(start) = start {
            found.insert(start, whole.end());
        }
    }
    found
}

fn skip_blank_lines(text: &str, from: usize) -> usize {
    let mut cursor = from;
    while cursor < text.len() {
        let end = text[cursor..].find('\n').map(|end| cursor + end);
        if !text[cursor..end.unwrap_or(text.len())].trim().is_empty() {
            break;
        }
        cursor = end.map_or(text.len(), |end| end + 1);
    }
    cursor
}

fn runs(text: &str) -> Vec<Run> {
    let ends = element_ends(text);
    let element_at = |from: usize| {
        let start = BLOCK_START
            .find_at(text, from)
            .filter(|found| found.start() == from)?;
        let tag = start.start() + start.as_str().find('<')?;
        ends.get(&tag).map(|end| (tag, *end))
    };
    let mut runs: Vec<Run> = Vec::new();
    let mut cursor = 0;
    while let Some(start) = BLOCK_START.find_at(text, cursor) {
        let start = start.start();
        let mut parts = Vec::new();
        let (mut end, mut next) = (start, start);
        while let Some((tag, tag_end)) = element_at(next) {
            parts.push(&text[tag..tag_end]);
            end = tag_end;
            next = skip_blank_lines(text, end);
        }
        if parts.is_empty() {
            cursor = text[start..]
                .find('\n')
                .map_or(text.len(), |end| start + end + 1);
            continue;
        }
        let line_end = text[end..].find('\n').map_or(text.len(), |at| end + at);
        let mut html = parts.join("\n");
        html.push_str(&text[end..line_end]);
        runs.push(Run {
            range: start..line_end,
            html,
        });
        cursor = line_end;
    }
    runs
}

fn replace_runs(text: &str, keep: &mut impl FnMut(String) -> String, out: &mut String) {
    let mut cursor = 0;
    for run in runs(text) {
        out.push_str(&text[cursor..run.range.start]);
        out.push_str("\n\n");
        out.push_str(&keep(run.html));
        out.push_str("\n\n");
        cursor = run.range.end;
    }
    out.push_str(&text[cursor..]);
}

pub(super) fn replace_raw_embeds(markdown: &str, mut keep: impl FnMut(String) -> String) -> String {
    if !TAG.is_match(markdown) {
        return markdown.to_owned();
    }
    let mut out = String::with_capacity(markdown.len());
    let mut tracker = CodeFenceTracker::default();
    let mut text = 0;
    let mut cursor = 0;
    for line in markdown.split_inclusive('\n') {
        if tracker.is_code_line(line) {
            replace_runs(&markdown[text..cursor], &mut keep, &mut out);
            out.push_str(line);
            text = cursor + line.len();
        }
        cursor += line.len();
    }
    replace_runs(&markdown[text..], &mut keep, &mut out);
    out
}

use std::{ops::Range, sync::LazyLock};

use regex::Regex;

use super::{
    marks::{Edge, RawLine, RawMark},
    scan::{Scan, callout_kind},
};
use crate::editor::present::{CalloutKind, tokens_in};

const FRONT_MATTER_LINES: usize = 500;

fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("valid raw Markdown pattern")
}

static CALLOUT: LazyLock<Regex> = LazyLock::new(|| pattern(r"^\s*>?\s*(\[!([\w-]+)\])"));
static KEY: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^(\s*)([A-Za-z_][\w .-]*?)(\s*:)(?:(\s+)(.*))?$"));
static ENTRY: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(\s*)(-)(\s+)(.*)$"));
static BLOCK_TEXT: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^[|>][+-]?[1-9]?[+-]?\s*(?:#.*)?$"));
static HIGHLIGHT: LazyLock<Regex> = LazyLock::new(|| pattern(r"==([^=\n]+?)=="));
static COMMENT: LazyLock<Regex> = LazyLock::new(|| pattern(r"%%(?:[^%]|%[^%])*%%"));
static FOOTNOTE: LazyLock<Regex> = LazyLock::new(|| pattern(r"\[\^([^\]\s]+)\]"));
static BLOCK_ID: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?:^|\s)(\^[A-Za-z0-9-]+)\s*$"));
static ADDRESS: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"https?://[^\s<>\]\)]+[^\s<>\]\).,;:!?]"));

pub fn callout(title: &str) -> Option<(CalloutKind, Range<usize>)> {
    let found = CALLOUT.captures(title)?;
    let label = found.get(1)?.range();
    Some((callout_kind(found.get(2)?.as_str()), label))
}

pub fn front_matter(scan: &mut Scan, text: &str) -> usize {
    let line = |scan: &Scan, index| scan.bytes_of(index, text);
    let is_fence = |scan: &Scan, index| text[line(scan, index)].trim() == "---";
    if scan.lines.len() < 2 || !is_fence(scan, 0) {
        return 0;
    }
    let limit = scan.lines.len().min(FRONT_MATTER_LINES);
    let Some(end) = (1..limit).find(|index| is_fence(scan, *index)) else {
        return 0;
    };
    let mut block_indent: Option<usize> = None;
    for index in 0..=end {
        scan.lines[index] = RawLine::Front(Edge::of(index, &(0..end + 1)));
        let own = line(scan, index);
        if index == 0 || index == end {
            scan.mark(own, RawMark::Syntax);
            continue;
        }
        let source = &text[own.clone()];
        let indent = source.len() - source.trim_start().len();
        if block_indent.is_some_and(|block| source.trim().is_empty() || indent > block) {
            continue;
        }
        block_indent = None;
        let at = |range: Range<usize>| own.start + range.start..own.start + range.end;
        if let Some(found) = KEY.captures(source) {
            if let Some(key) = found.get(2) {
                scan.mark(at(key.range()), RawMark::Key);
            }
            if let Some(value) = found.get(5) {
                scan.mark(at(value.range()), RawMark::Value);
                if BLOCK_TEXT.is_match(value.as_str()) {
                    block_indent = Some(indent);
                }
            }
        } else if let Some(found) = ENTRY.captures(source) {
            if let Some(mark) = found.get(2) {
                scan.mark(at(mark.range()), RawMark::KeyMark);
            }
            if let Some(value) = found.get(4) {
                scan.mark(at(value.range()), RawMark::Value);
            }
        }
    }
    (line(scan, end).end + 1).min(text.len())
}

pub fn glyph_marks(scan: &mut Scan, text: &str, first: usize) {
    let mut found = Vec::new();
    for index in first..scan.lines.len() {
        if matches!(scan.lines[index], RawLine::Code { .. } | RawLine::Front(_)) {
            continue;
        }
        let own = scan.bytes_of(index, text);
        let source = &text[own.clone()];
        if !source.contains(['#', '=', '%', '^', ':']) {
            continue;
        }
        let mut verbatim: Vec<Range<usize>> = Vec::new();
        for marked in scan.marks_in(&own) {
            if !marked.mark.is_verbatim() {
                continue;
            }
            match verbatim.last_mut() {
                Some(last) if marked.bytes.start < last.end => {
                    last.end = last.end.max(marked.bytes.end);
                }
                _ => verbatim.push(marked.bytes.clone()),
            }
        }
        let whole = |range: Range<usize>| own.start + range.start..own.start + range.end;
        let free = |bytes: &Range<usize>| {
            let after = verbatim.partition_point(|taken| taken.start <= bytes.start);
            after == 0 || verbatim[after - 1].end <= bytes.start
        };
        let mut add = |range: Range<usize>, mark| {
            let bytes = whole(range);
            if free(&bytes) {
                found.push((bytes, mark));
            }
        };
        for token in tokens_in(source, false) {
            add(token.bytes, RawMark::Tag);
        }
        for highlight in HIGHLIGHT.captures_iter(source) {
            let inner = highlight.get(1).map(|inner| inner.range());
            add(inner.unwrap_or_default(), RawMark::Highlight);
        }
        for comment in COMMENT.find_iter(source) {
            add(comment.range(), RawMark::Comment);
        }
        for note in FOOTNOTE.find_iter(source) {
            add(note.range(), RawMark::Footnote);
        }
        for address in ADDRESS.find_iter(source) {
            add(address.range(), RawMark::BareLink);
        }
        if let Some(id) = BLOCK_ID.captures(source).and_then(|found| found.get(1)) {
            add(id.range(), RawMark::BlockId);
        }
    }
    for (bytes, mark) in found {
        if mark == RawMark::Highlight {
            let owner = bytes.start - 2..bytes.end + 2;
            let (open, close) = (owner.start..bytes.start, bytes.end..owner.end);
            scan.mark(open.clone(), RawMark::Syntax);
            scan.mark(close.clone(), RawMark::Syntax);
            scan.hush(open, &owner);
            scan.hush(close, &owner);
        }
        scan.mark(bytes, mark);
    }
}

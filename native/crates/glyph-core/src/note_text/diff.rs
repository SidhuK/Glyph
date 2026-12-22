use super::code_fence::CodeFenceTracker;
use super::diff_words::{diff_words, DiffSegment, DiffSegmentKind};
use regex::Regex;
use std::sync::LazyLock;

const MIN_PAIR_SIMILARITY: f64 = 0.4;
const CONTEXT_LINES: usize = 3;

static HEADING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(#{1,6})\s+").expect("heading pattern is valid"));
static LIST_ITEM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\s*)(?:[-*+]|([0-9]+)[.)])\s+(?:\[([ xX])\]\s+)?")
        .expect("list item pattern is valid")
});
static TABLE_DIVIDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?\s*$")
        .expect("table divider pattern is valid")
});

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiffBlock {
    Heading { level: usize },
    Item { marker: String, depth: usize },
    Row,
    Quote,
    Code,
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffRowKind {
    Context,
    Add,
    Delete,
    Change,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoteDiffRow {
    Fold {
        count: usize,
    },
    Line {
        kind: DiffRowKind,
        block: DiffBlock,
        cells: Vec<Vec<DiffSegment>>,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NoteDiff {
    pub created: bool,
    pub rows: Vec<NoteDiffRow>,
}

struct ParsedLine {
    block: DiffBlock,
    prefix: String,
    cells: Vec<String>,
}

impl ParsedLine {
    fn new(block: DiffBlock, prefix: &str, content: &str) -> Self {
        Self {
            block,
            prefix: prefix.to_string(),
            cells: vec![content.to_string()],
        }
    }
}

fn split_table_cells(line: &str) -> Vec<String> {
    let trimmed = line.trim();
    let inner = trimmed.strip_prefix('|').unwrap_or(trimmed);
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    let mut cells = Vec::new();
    let mut start = 0;
    for (index, _) in inner.match_indices('|') {
        if inner[..index].ends_with('\\') {
            continue;
        }
        cells.push(inner[start..index].trim().to_string());
        start = index + 1;
    }
    cells.push(inner[start..].trim().to_string());
    cells
}

fn parse_line(line: &str, code: bool) -> ParsedLine {
    if code {
        return ParsedLine::new(DiffBlock::Code, "```", line);
    }
    if let Some(heading) = HEADING.captures(line) {
        let level = heading[1].len();
        let prefix = &heading[0];
        return ParsedLine::new(DiffBlock::Heading { level }, prefix, &line[prefix.len()..]);
    }
    if let Some(item) = LIST_ITEM.captures(line) {
        let prefix = &item[0];
        let marker = match (item.get(3), item.get(2)) {
            (Some(task), _) if task.as_str() == " " => "☐".to_string(),
            (Some(_), _) => "☑".to_string(),
            (None, Some(ordinal)) => format!("{}.", ordinal.as_str()),
            (None, None) => "•".to_string(),
        };
        let indent = item[1].replace('\t', "  ").chars().count();
        return ParsedLine::new(
            DiffBlock::Item {
                marker,
                depth: indent / 2,
            },
            prefix,
            &line[prefix.len()..],
        );
    }
    if line.trim_start().starts_with('|') {
        return ParsedLine {
            block: DiffBlock::Row,
            prefix: "|".to_string(),
            cells: split_table_cells(line),
        };
    }
    if let Some(quote) = line.strip_prefix('>') {
        let content = quote.strip_prefix(char::is_whitespace).unwrap_or(quote);
        return ParsedLine::new(DiffBlock::Quote, ">", content);
    }
    ParsedLine::new(DiffBlock::Text, "", line)
}

fn similarity(cells: &[Vec<DiffSegment>]) -> f64 {
    let size = |kind: DiffSegmentKind| -> usize {
        cells
            .iter()
            .flatten()
            .filter(|segment| segment.kind == kind)
            .map(|segment| {
                segment
                    .text
                    .chars()
                    .filter(|letter| !letter.is_whitespace())
                    .count()
            })
            .sum()
    };
    let same = size(DiffSegmentKind::Same);
    let longest = same + size(DiffSegmentKind::Delete).max(size(DiffSegmentKind::Add));
    if longest == 0 {
        0.0
    } else {
        same as f64 / longest as f64
    }
}

fn pair_change(before: &ParsedLine, after: &ParsedLine) -> Option<NoteDiffRow> {
    if before.prefix != after.prefix
        || before.cells.len() != after.cells.len()
        || before.block == DiffBlock::Code
    {
        return None;
    }
    let cells = before
        .cells
        .iter()
        .zip(&after.cells)
        .map(|(before, after)| diff_words(before, after))
        .collect::<Option<Vec<_>>>()?;
    (similarity(&cells) >= MIN_PAIR_SIMILARITY).then(|| NoteDiffRow::Line {
        kind: DiffRowKind::Change,
        block: after.block.clone(),
        cells,
    })
}

fn plain_row(kind: DiffRowKind, segment: DiffSegmentKind, line: ParsedLine) -> NoteDiffRow {
    NoteDiffRow::Line {
        kind,
        block: line.block,
        cells: line
            .cells
            .into_iter()
            .map(|text| {
                vec![DiffSegment {
                    kind: segment,
                    text,
                }]
            })
            .collect(),
    }
}

fn parse_content(text: &str, side: &mut CodeFenceTracker) -> Option<ParsedLine> {
    let code = side.update(text) || side.is_inside();
    let divider = text.contains('|') && TABLE_DIVIDER.is_match(text);
    (code || !(text.trim().is_empty() || divider)).then(|| parse_line(text, code))
}

#[derive(Default)]
struct DiffReader {
    rows: Vec<NoteDiffRow>,
    before: CodeFenceTracker,
    after: CodeFenceTracker,
    changed: bool,
    removed: Vec<ParsedLine>,
    added: Vec<ParsedLine>,
    unchanged: Vec<Option<ParsedLine>>,
}

impl DiffReader {
    fn flush_unchanged(&mut self, is_last: bool) {
        let head = if self.changed { CONTEXT_LINES } else { 0 };
        let tail = if is_last { 0 } else { CONTEXT_LINES };
        let total = self.unchanged.len();
        let folded = total.saturating_sub(head + tail);
        for (index, line) in std::mem::take(&mut self.unchanged).into_iter().enumerate() {
            if folded > 0 && index == head {
                self.rows.push(NoteDiffRow::Fold { count: folded });
            }
            if folded > 0 && (head..head + folded).contains(&index) {
                continue;
            }
            self.rows.extend(
                line.map(|line| plain_row(DiffRowKind::Context, DiffSegmentKind::Same, line)),
            );
        }
    }

    fn flush_changes(&mut self) {
        let removed = std::mem::take(&mut self.removed);
        let added = std::mem::take(&mut self.added);
        let paired = (removed.len() == added.len())
            .then(|| {
                removed
                    .iter()
                    .zip(&added)
                    .map(|(before, after)| pair_change(before, after))
                    .collect::<Option<Vec<_>>>()
            })
            .flatten();
        if let Some(rows) = paired {
            self.rows.extend(rows);
            return;
        }
        self.rows.extend(
            removed
                .into_iter()
                .map(|line| plain_row(DiffRowKind::Delete, DiffSegmentKind::Delete, line)),
        );
        self.rows.extend(
            added
                .into_iter()
                .map(|line| plain_row(DiffRowKind::Add, DiffSegmentKind::Add, line)),
        );
    }

    fn read(&mut self, line: &str) {
        if let Some(text) = line.strip_prefix(' ') {
            self.flush_changes();
            self.before.update(text);
            let parsed = parse_content(text, &mut self.after);
            self.unchanged.push(parsed);
        } else if let Some(text) = line.strip_prefix('-') {
            self.start_change();
            self.removed.extend(parse_content(text, &mut self.before));
        } else if let Some(text) = line.strip_prefix('+') {
            self.start_change();
            self.added.extend(parse_content(text, &mut self.after));
        }
    }

    fn start_change(&mut self) {
        self.flush_unchanged(false);
        self.changed = true;
    }
}

pub fn parse_note_diff(diff: &str) -> NoteDiff {
    let mut reader = DiffReader::default();
    let mut created = false;
    let mut in_hunk = false;
    for line in diff.split('\n') {
        if line.starts_with("@@") {
            in_hunk = true;
        } else if in_hunk {
            reader.read(line);
        } else if line.starts_with("new file mode") {
            created = true;
        }
    }
    reader.flush_changes();
    reader.flush_unchanged(true);
    NoteDiff {
        created,
        rows: reader.rows,
    }
}

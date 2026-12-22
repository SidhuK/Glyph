use regex::Regex;
use std::sync::LazyLock;

const MAX_WORD_DIFF_CELLS: usize = 250_000;

static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\s+|[[\p{L}\p{M}\p{N}_]--[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}]]+|\S",
    )
    .expect("word pattern is valid")
});

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffSegmentKind {
    Same,
    Add,
    Delete,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffSegment {
    pub kind: DiffSegmentKind,
    pub text: String,
}

fn push(segments: &mut Vec<DiffSegment>, kind: DiffSegmentKind, text: &str) {
    match segments.last_mut() {
        Some(last) if last.kind == kind => last.text.push_str(text),
        _ => segments.push(DiffSegment {
            kind,
            text: text.to_string(),
        }),
    }
}

fn common_lengths(before: &[&str], after: &[&str]) -> Vec<u32> {
    let width = after.len() + 1;
    let mut lengths = vec![0_u32; (before.len() + 1) * width];
    for row in (0..before.len()).rev() {
        for column in (0..after.len()).rev() {
            lengths[row * width + column] = if before[row] == after[column] {
                lengths[(row + 1) * width + column + 1] + 1
            } else {
                lengths[(row + 1) * width + column].max(lengths[row * width + column + 1])
            };
        }
    }
    lengths
}

pub fn diff_words(before: &str, after: &str) -> Option<Vec<DiffSegment>> {
    let before: Vec<&str> = TOKEN
        .find_iter(before)
        .map(|token| token.as_str())
        .collect();
    let after: Vec<&str> = TOKEN.find_iter(after).map(|token| token.as_str()).collect();
    if before.len() * after.len() > MAX_WORD_DIFF_CELLS {
        return None;
    }
    let width = after.len() + 1;
    let lengths = common_lengths(&before, &after);
    let mut segments = Vec::new();
    let (mut row, mut column) = (0, 0);
    while row < before.len() || column < after.len() {
        let has_before = row < before.len();
        let has_after = column < after.len();
        if has_before && has_after && before[row] == after[column] {
            push(&mut segments, DiffSegmentKind::Same, before[row]);
            row += 1;
            column += 1;
        } else if !has_after
            || (has_before
                && lengths[(row + 1) * width + column] >= lengths[row * width + column + 1])
        {
            push(&mut segments, DiffSegmentKind::Delete, before[row]);
            row += 1;
        } else {
            push(&mut segments, DiffSegmentKind::Add, after[column]);
            column += 1;
        }
    }
    Some(segments)
}

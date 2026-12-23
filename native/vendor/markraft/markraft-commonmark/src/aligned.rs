//! Carries an edit into a block's own source line by line, for a block whose
//! spelling the leaf patcher cannot follow — a table inside a list, a
//! list indented with tabs. The writer spells the block before the edit and
//! after it; each line it spelled the same both times keeps its source line, so
//! only the lines the edit changed are respelled.

/// More pairs of lines than this are not compared: such a block is respelled.
const MOST_PAIRS: usize = 4_000_000;

/// `raw`, the source of the block the writer spells `old`, with the change
/// that makes the writer spell it `new`. `None` when a changed line has no
/// line of its own in the source, or no line is left as it was.
///
/// The writer lines up a numbered list's markers, so its tenth item indents the
/// nine before it. Such lines are first taken for unchanged; where that does
/// not read back, as `reads` answers, they are respelled too.
pub(crate) fn carry_edit(
    old: &str,
    new: &str,
    raw: &str,
    newline: &str,
    reads: impl Fn(&str) -> bool,
) -> Option<String> {
    let old: Vec<&str> = old.lines().collect();
    let new: Vec<&str> = new.lines().collect();
    let raws: Vec<(&str, &str)> = raw.split_inclusive('\n').map(cut_ending).collect();
    let loosely = |old: &str, new: &str| old == new || unpadded(old) == unpadded(new);
    let narrow: Vec<String> = new.iter().map(|line| narrowed(line)).collect();
    let narrow: Vec<&str> = narrow.iter().map(String::as_str).collect();
    carry(&old, &narrow, &raws, newline, loosely)
        .filter(|text| reads(text))
        .or_else(|| {
            carry(&old, &new, &raws, newline, |old, new| old == new).filter(|text| reads(text))
        })
}

fn carry(
    old: &[&str],
    new: &[&str],
    raws: &[(&str, &str)],
    newline: &str,
    same: impl Fn(&str, &str) -> bool,
) -> Option<String> {
    if old.len() * raws.len() > MOST_PAIRS {
        return None;
    }
    let start = old.iter().zip(new).take_while(|(a, b)| same(a, b)).count();
    let room = old.len().min(new.len()) - start;
    let tail = old.iter().rev().zip(new.iter().rev()).take(room);
    let end = tail.take_while(|(a, b)| same(a, b)).count();
    let (old_end, new_end) = (old.len() - end, new.len() - end);
    if (old_end - start) * (new_end - start) > MOST_PAIRS {
        return None;
    }

    let old_keys: Vec<String> = old.iter().map(|line| key(line)).collect();
    let raw_keys: Vec<String> = raws.iter().map(|(line, _)| key(line)).collect();
    let mut stands_at: Vec<Option<usize>> = vec![None; old.len()];
    for (o, r) in longest(old.len(), raws.len(), |o, r| {
        match old_keys[o] == raw_keys[r] {
            true => 4,
            false => usize::from(likeness(old[o], raws[r].0) > 1),
        }
    }) {
        stands_at[o] = Some(r);
    }

    let mut from: Vec<Option<usize>> = (0..start).map(Some).collect();
    from.resize(new_end, None);
    from.extend((old_end..old.len()).map(Some));
    for (o, n) in longest(old_end - start, new_end - start, |o, n| {
        let (old, new) = (old[start + o], new[start + n]);
        if same(old, new) {
            3
        } else {
            likeness(old, new)
        }
    }) {
        from[start + n] = Some(start + o);
    }

    let mut kept = vec![false; old.len()];
    for o in from.iter().flatten() {
        kept[*o] = true;
    }
    let dropped: Vec<usize> = (0..old.len())
        .filter(|o| !kept[*o])
        .filter_map(|o| stands_at[o])
        .collect();
    let mut out = String::new();
    let mut at = 0;
    let trivia = |out: &mut String, lines: std::ops::Range<usize>| {
        for r in lines.filter(|r| dropped.binary_search(r).is_err()) {
            out.push_str(raws[r].0);
            out.push_str(raws[r].1);
        }
    };
    let mut lead = (0, String::new());
    let mut untouched = false;
    for (n, line) in new.iter().enumerate() {
        let Some(o) = from[n] else {
            part(&mut out, newline);
            if !line.trim().is_empty() && indent(line) >= lead.0 {
                out.push_str(&lead.1);
                out.push_str(&line[lead.0..]);
            } else {
                out.push_str(line);
            }
            out.push_str(newline);
            continue;
        };
        let Some(r) = stands_at[o] else {
            if same(old[o], line) {
                continue;
            }
            return None;
        };
        if r < at {
            return None;
        }
        trivia(&mut out, at..r);
        at = r + 1;
        part(&mut out, newline);
        let text = if same(old[o], line) {
            untouched |= !raws[r].0.trim().is_empty();
            raws[r].0.to_owned()
        } else {
            respell(raws[r].0, old[o], line)
        };
        if !line.trim().is_empty() {
            lead = (indent(line), text[..indent(&text)].to_owned());
        }
        out.push_str(&text);
        out.push_str(raws[r].1);
    }
    trivia(&mut out, at..raws.len());
    if raws.len() > 1 && !untouched {
        return None;
    }
    if raws.last().is_none_or(|(_, ending)| ending.is_empty()) {
        let end = out.trim_end_matches(['\r', '\n']).len();
        out.truncate(end);
    }
    Some(out)
}

/// The bytes of the spaces and tabs `line` starts with. A wide space is text.
fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches([' ', '\t']).len()
}

/// A numbered line's marker, and what follows the room after it.
fn numbered(line: &str) -> Option<(&str, &str)> {
    let digits = line.trim_start_matches(|letter: char| letter.is_ascii_digit());
    let rest = digits.strip_prefix(['.', ')'])?;
    let text = rest.trim_start_matches(' ');
    let marked = digits.len() < line.len() && rest.len() > text.len() && !text.is_empty();
    marked.then(|| (&line[..line.len() - rest.len()], text))
}

fn unpadded(line: &str) -> (&str, &str) {
    let text = line.trim_start_matches(' ');
    numbered(text).unwrap_or(("", text))
}

/// `line` with one space after its number.
fn narrowed(line: &str) -> String {
    let text = line.trim_start_matches(' ');
    match numbered(text) {
        Some((marker, rest)) => [&line[..line.len() - text.len()], marker, " ", rest].concat(),
        None => line.to_owned(),
    }
}

fn cut_ending(line: &str) -> (&str, &str) {
    let text = line.strip_suffix('\n').unwrap_or(line);
    let text = text.strip_suffix('\r').unwrap_or(text);
    line.split_at(text.len())
}

fn part(out: &mut String, newline: &str) {
    if !out.is_empty() && !out.ends_with('\n') {
        out.push_str(newline);
    }
}

/// What a line says, without what two spellings of it may differ by: the
/// room before and between its words, a bullet's sign, escapes, a table's
/// outer pipes and the length of its rules.
fn key(line: &str) -> String {
    let mut text = line.trim_start_matches([' ', '\t', '>']);
    if let Some(rest) = text.strip_prefix(['*', '+', '-'])
        && rest.starts_with([' ', '\t'])
    {
        text = rest;
    }
    let mut key = String::with_capacity(text.len());
    for letter in text.chars() {
        let skipped = letter.is_whitespace()
            || matches!(letter, '\\' | '|')
            || (letter == '-' && key.ends_with('-'));
        if !skipped {
            key.push(letter);
        }
    }
    key
}

/// How much two spelled lines have in common: 3 for the same line, down to
/// 0 for lines that are not one line edited.
fn likeness(old: &str, new: &str) -> usize {
    if old == new {
        return 3;
    }
    let (a, b) = (old.trim(), new.trim());
    if a.is_empty() || b.is_empty() {
        return 0;
    }
    let (head, tail) = common(a, b);
    let shorter = a.len().min(b.len());
    match (head + tail) * 2 >= shorter {
        true => 2,
        false => usize::from(head + tail > 0),
    }
}

/// The bytes `a` and `b` share at their start, and at their end past that.
fn common(a: &str, b: &str) -> (usize, usize) {
    let same = |(a, b): &(char, char)| a == b;
    let head: usize = a
        .chars()
        .zip(b.chars())
        .take_while(same)
        .map(|(letter, _)| letter.len_utf8())
        .sum();
    let tail = a[head..].chars().rev().zip(b[head..].chars().rev());
    (
        head,
        tail.take_while(same)
            .map(|(letter, _)| letter.len_utf8())
            .sum(),
    )
}

/// The source line `raw` that the writer spells `old`, with the change to `new`.
fn respell(raw: &str, old: &str, new: &str) -> String {
    let own = raw.trim_start_matches(' ');
    let items = [
        own,
        old.trim_start_matches(' '),
        new.trim_start_matches(' '),
    ]
    .map(numbered);
    if let [Some((marker, text)), Some((was, old)), Some((is, new))] = items
        && was != is
    {
        let room = &own[marker.len()..own.len() - text.len()];
        let indent = &raw[..raw.len() - own.len()];
        return [indent, is, room, &respell(text, old, new)].concat();
    }
    let (head, tail) = common(old, new);
    for body in [raw, raw.trim_end()] {
        let (_, shared) = common_ends(body, old);
        if old.len() - head <= shared {
            let kept = body.len() - (old.len() - head);
            return [&body[..kept], &new[head..], &raw[body.len()..]].concat();
        }
    }
    let (shared, _) = common_ends(raw, old);
    if old.len() - tail <= shared {
        let kept = old.len() - tail;
        return [&new[..new.len() - tail], &raw[kept..]].concat();
    }
    let lead = |line: &str| line.len() - line.trim_start_matches([' ', '\t', '>']).len();
    [&raw[..lead(raw)], &new[lead(new)..]].concat()
}

/// The bytes `a` and `b` share at their start, and those they share at their end.
fn common_ends(a: &str, b: &str) -> (usize, usize) {
    let same = |(a, b): &(char, char)| a == b;
    let width = |(letter, _): (char, char)| letter.len_utf8();
    (
        a.chars().zip(b.chars()).take_while(same).map(width).sum(),
        a.chars()
            .rev()
            .zip(b.chars().rev())
            .take_while(same)
            .map(width)
            .sum(),
    )
}

/// The pairing of `a` lines with `b` lines, in order, whose scores add up to
/// the most. Lines at the ends that score are paired at once.
fn longest(a: usize, b: usize, score: impl Fn(usize, usize) -> usize) -> Vec<(usize, usize)> {
    let mut best = vec![0u32; (a + 1) * (b + 1)];
    let cell = |i: usize, j: usize| i * (b + 1) + j;
    for i in (0..a).rev() {
        for j in (0..b).rev() {
            let paired = score(i, j) as u32;
            let both = if paired > 0 {
                paired + best[cell(i + 1, j + 1)]
            } else {
                0
            };
            best[cell(i, j)] = both.max(best[cell(i + 1, j)]).max(best[cell(i, j + 1)]);
        }
    }
    let (mut i, mut j, mut pairs) = (0, 0, Vec::new());
    while i < a && j < b {
        let paired = score(i, j) as u32;
        if paired > 0 && best[cell(i, j)] == paired + best[cell(i + 1, j + 1)] {
            pairs.push((i, j));
            i += 1;
            j += 1;
        } else if best[cell(i, j)] == best[cell(i + 1, j)] {
            i += 1;
        } else {
            j += 1;
        }
    }
    pairs
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    fn carry_edit(old: &str, new: &str, raw: &str, newline: &str) -> Option<String> {
        super::carry_edit(old, new, raw, newline, |_| true)
    }

    #[test]
    fn a_tenth_item_leaves_the_first_nine_alone() {
        let list = |items: std::ops::RangeInclusive<usize>, pad: &str| -> String {
            items
                .map(|item| format!("{item}.{pad}item {item}\n"))
                .collect()
        };
        let (old, raw) = (list(1..=9, " "), list(1..=9, " "));
        let new = list(1..=9, "  ") + "10. item 10\n";
        assert_eq!(carry_edit(&old, &new, &raw, "\n"), Some(list(1..=10, " ")));
    }

    #[test]
    fn only_the_edited_line_changes() {
        let raw = "* a\r\n\r\n\t|x|y|\r\n\t|-|-|\r\n\t|1|2|\r\n\t|3|4|\r\n* b";
        let old = "- a\n\n  | x | y |\n  | --- | --- |\n  | 1 | 2 |\n  | 3 | 4 |\n- b\n";
        let new = old.replace("- a\n", "- aQ\n");
        let changed = raw.replace("* a", "* aQ");
        assert_eq!(carry_edit(old, &new, raw, "\r\n"), Some(changed));
        let new = old.replace("| 2 |", "| 2Q |");
        let changed = raw.replace("|1|2|", "| 1 | 2Q |");
        assert_eq!(carry_edit(old, &new, raw, "\r\n"), Some(changed));
    }

    #[test]
    fn lines_come_and_go() {
        let raw = "*  a\n*  b\n*  c\n";
        let old = "- a\n- b\n- c\n";
        assert_eq!(
            carry_edit(old, "- a\n- c\n", raw, "\n").as_deref(),
            Some("*  a\n*  c\n")
        );
        assert_eq!(
            carry_edit(old, "- a\n- b\n- new\n- c\n", raw, "\n").as_deref(),
            Some("*  a\n*  b\n- new\n*  c\n")
        );
    }

    #[test]
    fn a_wide_space_is_text_rather_than_indentation() {
        let new = "- a\n\n  b\n\u{3000}c\n\n  d\n";
        assert_eq!(
            carry_edit("- a\n\n  b\n\n  d\n", new, "* a\n\n  b\n\n  d\n", "\n").as_deref(),
            Some("* a\n\n  b\n\u{3000}c\n\n  d\n")
        );
    }
}

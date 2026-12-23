use super::sheet::{Sheet, Spot};

pub(super) fn paragraph(sheet: &Sheet, from: Spot, forward: bool) -> Option<Spot> {
    let blank = |line: usize| sheet.line(line).trim().is_empty();
    let mut line = from.line;
    if forward {
        while line < sheet.len() && blank(line) {
            line += 1;
        }
        while line < sheet.len() && !blank(line) {
            line += 1;
        }
        let end = sheet.end();
        let spot = if line < sheet.len() {
            Spot::new(line, 0)
        } else {
            end
        };
        return (spot != from).then_some(spot);
    }
    while line > 0 && blank(line) {
        line -= 1;
    }
    while line > 0 && !blank(line) {
        line -= 1;
    }
    (Spot::new(line, 0) != from).then(|| Spot::new(line, 0))
}

fn sentence_starts(sheet: &Sheet, line: usize) -> Vec<usize> {
    let letters = sheet.letters(line);
    if letters.is_empty() {
        let after_text = line > 0 && !sheet.line(line - 1).is_empty();
        return if after_text { vec![0] } else { Vec::new() };
    }
    let mut starts = Vec::new();
    if line == 0 || sheet.line(line - 1).trim_end().is_empty() || ends_sentence(sheet, line - 1) {
        starts.push(sheet.first_text(line));
    }
    let mut at = 0;
    while at < letters.len() {
        if matches!(letters[at], '.' | '!' | '?') {
            let mut after = at + 1;
            while matches!(letters.get(after), Some(')' | ']' | '"' | '\'')) {
                after += 1;
            }
            let gap = after;
            while letters
                .get(after)
                .is_some_and(|letter| letter.is_whitespace())
            {
                after += 1;
            }
            if after > gap && after < letters.len() {
                starts.push(after);
            }
            at = after.max(at + 1);
        } else {
            at += 1;
        }
    }
    starts
}

fn ends_sentence(sheet: &Sheet, line: usize) -> bool {
    let text = sheet.line(line).trim_end();
    text.trim_end_matches([')', ']', '"', '\''])
        .ends_with(['.', '!', '?'])
}

pub fn sentence(sheet: &Sheet, from: Spot, forward: bool) -> Option<Spot> {
    if forward {
        for line in from.line..sheet.len() {
            let starts = sentence_starts(sheet, line);
            let next = starts
                .into_iter()
                .find(|at| line > from.line || *at > from.column);
            if let Some(column) = next {
                return Some(Spot::new(line, column));
            }
        }
        return (from != sheet.end()).then(|| sheet.end());
    }
    for line in (0..=from.line).rev() {
        let starts = sentence_starts(sheet, line);
        let before = starts
            .into_iter()
            .rfind(|at| line < from.line || *at < from.column);
        if let Some(column) = before {
            return Some(Spot::new(line, column));
        }
    }
    (from != Spot::new(0, 0)).then(|| Spot::new(0, 0))
}

use super::{
    area::Area,
    command::Operator,
    sheet::{Sheet, Spot, indent_of, width},
};

pub const STEP: &str = "  ";

pub fn swap_case(text: &str) -> String {
    text.chars()
        .flat_map(|letter| -> Vec<char> {
            if letter.is_uppercase() {
                letter.to_lowercase().collect()
            } else {
                letter.to_uppercase().collect()
            }
        })
        .collect()
}

fn rotate(text: &str) -> String {
    let turned = |letter: char, first: u8| char::from((letter as u8 - first + 13) % 26 + first);
    text.chars()
        .map(|letter| match letter {
            'a'..='z' => turned(letter, b'a'),
            'A'..='Z' => turned(letter, b'A'),
            letter => letter,
        })
        .collect()
}

pub fn shifted(line: &str, deeper: bool, times: usize) -> String {
    if line.trim().is_empty() {
        return line.to_owned();
    }
    if deeper {
        return [&STEP.repeat(times), line].concat();
    }
    let mut rest = line;
    for _ in 0..times {
        rest = match rest.strip_prefix('\t') {
            Some(rest) => rest,
            None => {
                let blank = rest.len() - rest.trim_start_matches(' ').len();
                &rest[blank.min(STEP.len())..]
            }
        };
    }
    rest.to_owned()
}

fn wrapped(lines: &[String], most: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut open = false;
    for line in lines {
        if line.trim().is_empty() {
            out.push(line.clone());
            open = false;
            continue;
        }
        if !open {
            out.push(indent_of(line).to_owned());
            open = true;
        }
        let mut words = line.split_whitespace().peekable();
        let mut is_seam = true;
        while let Some(word) = words.next() {
            let is_whole_line = std::mem::take(&mut is_seam) && words.peek().is_none();
            let most = most.saturating_sub(is_whole_line.into());
            let Some(last) = out.last_mut() else {
                continue;
            };
            let empty = last.trim().is_empty();
            if !empty && width(last) + 1 + width(word) > most {
                let lead = indent_of(last).to_owned();
                out.push(lead + word);
            } else {
                if !empty {
                    last.push(' ');
                }
                last.push_str(word);
            }
        }
    }
    out
}

pub fn remove(area: &Area, sheet: &mut Sheet) {
    match area {
        Area::Lines(first, last) => {
            sheet.rewrite(*first..*last + 1, Vec::new());
            let line = (*first).min(sheet.len() - 1);
            sheet.cursor = Spot::new(line, sheet.first_text(line));
        }
        area => {
            for (from, to) in area.parts(sheet).into_iter().rev() {
                sheet.cut(from, to);
            }
            sheet.cursor = area.start();
        }
    }
}

pub fn change_text(operator: Operator, area: &Area, times: usize, sheet: &mut Sheet) {
    match operator {
        Operator::Lower => area.map(sheet, str::to_lowercase),
        Operator::Upper => area.map(sheet, str::to_uppercase),
        Operator::Swap => area.map(sheet, swap_case),
        Operator::Rotate => area.map(sheet, rotate),
        Operator::Indent | Operator::Outdent => {
            let lines = area.lines();
            let deeper = operator == Operator::Indent;
            let first = *lines.start();
            let text = lines
                .clone()
                .map(|line| shifted(sheet.line(line), deeper, times))
                .collect();
            sheet.rewrite(first..*lines.end() + 1, text);
            sheet.cursor = Spot::new(first, sheet.first_text(first));
            return;
        }
        Operator::Delete
        | Operator::Change
        | Operator::Yank
        | Operator::Reindent
        | Operator::Wrap { .. } => return,
    }
    if !matches!(area, Area::Lines(..)) {
        sheet.cursor = area.start();
    }
}

pub fn wrap(area: &Area, most: usize, sheet: &mut Sheet) {
    let lines = area.lines();
    let first = *lines.start();
    let text: Vec<_> = lines
        .clone()
        .map(|line| sheet.line(line).to_owned())
        .collect();
    let text = wrapped(&text, most);
    let last = first + text.len() - 1;
    sheet.rewrite(first..*lines.end() + 1, text);
    sheet.cursor = Spot::new(last, sheet.first_text(last));
}

pub fn join(sheet: &mut Sheet, first: usize, last: usize, spaces: bool) -> bool {
    let last = last.max(first + 1).min(sheet.len() - 1);
    if last == first {
        return false;
    }
    let mut whole = sheet.line(first).to_owned();
    let mut seam = width(&whole);
    for line in first + 1..=last {
        let next = sheet.line(line);
        seam = width(&whole);
        if !spaces {
            whole.push_str(next);
            continue;
        }
        let next = next.trim_start();
        let glue = !next.is_empty()
            && !next.starts_with(')')
            && !whole.is_empty()
            && !whole.ends_with([' ', '\t']);
        if glue {
            whole.push(' ');
        }
        whole.push_str(next);
    }
    sheet.rewrite(first..last + 1, vec![whole]);
    sheet.cursor = Spot::new(first, seam);
    true
}

pub fn add_to_number(sheet: &mut Sheet, by: i64) -> bool {
    let spot = sheet.cursor;
    let letters = sheet.letters(spot.line);
    let digit = |at: usize| letters.get(at).is_some_and(char::is_ascii_digit);
    let Some(mut start) = (spot.column..letters.len()).find(|at| digit(*at)) else {
        return false;
    };
    while start > 0 && digit(start - 1) {
        start -= 1;
    }
    let mut end = start;
    while digit(end) {
        end += 1;
    }
    let minus = start > 0
        && letters[start - 1] == '-'
        && !(start > 1 && letters[start - 2].is_alphanumeric());
    let begin = start - usize::from(minus);
    let old: String = letters[begin..end].iter().collect();
    let Some(new) = old.parse::<i64>().ok().and_then(|old| old.checked_add(by)) else {
        return false;
    };
    let padded = letters[start] == '0' && end - start > 1;
    let new = if padded {
        let sign = if new < 0 { "-" } else { "" };
        format!("{sign}{:0>1$}", new.unsigned_abs(), end - start)
    } else {
        new.to_string()
    };
    sheet.cut(Spot::new(spot.line, begin), Spot::new(spot.line, end));
    sheet.put(Spot::new(spot.line, begin), &new);
    sheet.cursor = Spot::new(spot.line, begin + width(&new) - 1);
    true
}

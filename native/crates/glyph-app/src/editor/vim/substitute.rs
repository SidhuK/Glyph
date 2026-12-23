use std::ops::Range;

use markraft_vim::ex::Substitute;
use regex::Regex;

use super::{
    search::{compile, is_any_case},
    sheet::Sheet,
};

fn template(text: &str) -> String {
    text.replace("\\n", "\n")
        .replace("\\r", "\n")
        .replace("\\t", "\t")
}

pub fn without_asking(line: &str) -> (String, bool) {
    let mut letters = line.char_indices().skip(1);
    let Some((_, delimiter)) = letters.next() else {
        return (line.to_owned(), false);
    };
    let mut escaped = false;
    let mut ends = letters.filter(|(_, letter)| {
        let ends = *letter == delimiter && !escaped;
        escaped = *letter == '\\' && !escaped;
        ends
    });
    let Some((end, _)) = ends.nth(1) else {
        return (line.to_owned(), false);
    };
    let (body, flags) = line.split_at(end);
    (
        [body, &flags.replace('c', "")].concat(),
        flags.contains('c'),
    )
}

pub fn prepared(wanted: &Substitute) -> Option<(Regex, String)> {
    let any_case = wanted
        .ignore_case
        .unwrap_or_else(|| is_any_case(&wanted.pattern));
    let regex = compile(&wanted.pattern, any_case)?;
    Some((regex, template(&wanted.replacement)))
}

pub fn replace(
    regex: &Regex,
    with: &str,
    every: bool,
    lines: Range<usize>,
    sheet: &mut Sheet,
) -> Option<(usize, usize)> {
    let limit = usize::from(!every);
    let mut changed = None;
    let mut found = 0;
    let mut line = lines.start;
    let mut end = lines.end;
    while line < end {
        let text = sheet.line(line);
        if !regex.is_match(text) {
            line += 1;
            continue;
        }
        found += regex
            .find_iter(text)
            .take(if every { usize::MAX } else { 1 })
            .count();
        let new: Vec<String> = regex
            .replacen(text, limit, with)
            .split('\n')
            .map(str::to_owned)
            .collect();
        let count = new.len();
        sheet.rewrite(line..line + 1, new);
        line += count;
        end += count - 1;
        changed = Some(line - 1);
    }
    changed.map(|line| (line, found))
}

fn first_number(text: &str, number: &Regex) -> Option<i64> {
    number.find(text)?.as_str().parse().ok()
}

pub fn sorted(mut lines: Vec<String>, options: &str) -> Vec<String> {
    let (reverse, flags) = match options.trim().strip_prefix('!') {
        Some(flags) => (true, flags.trim()),
        None => (false, options.trim()),
    };
    if flags.contains('n')
        && let Some(number) = compile(r"-?\d+", false)
    {
        lines.sort_by_cached_key(|line| {
            let value = first_number(line, &number);
            (value.is_some(), value)
        });
    } else if flags.contains('i') {
        lines.sort_by_cached_key(|line| line.to_lowercase());
    } else {
        lines.sort();
    }
    if reverse {
        lines.reverse();
    }
    if flags.contains('u') {
        lines.dedup_by(|one, other| match flags.contains('i') {
            true => one.to_lowercase() == other.to_lowercase(),
            false => one == other,
        });
    }
    lines
}

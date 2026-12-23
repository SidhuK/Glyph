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

pub fn replace(
    wanted: &Substitute,
    lines: Range<usize>,
    sheet: &mut Sheet,
) -> Option<Option<usize>> {
    let any_case = wanted
        .ignore_case
        .unwrap_or_else(|| is_any_case(&wanted.pattern));
    let regex = compile(&wanted.pattern, any_case)?;
    let with = template(&wanted.replacement);
    let limit = usize::from(!wanted.every);
    let mut changed = None;
    let mut line = lines.start;
    let mut end = lines.end;
    while line < end {
        let text = sheet.line(line);
        if !regex.is_match(text) {
            line += 1;
            continue;
        }
        let new: Vec<String> = regex
            .replacen(text, limit, with.as_str())
            .split('\n')
            .map(str::to_owned)
            .collect();
        let count = new.len();
        sheet.rewrite(line..line + 1, new);
        line += count;
        end += count - 1;
        changed = Some(line - 1);
    }
    Some(changed)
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

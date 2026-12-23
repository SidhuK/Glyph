use super::{engine::Engine, search::Search, sheet::Sheet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Lines {
    pub(super) first: usize,
    pub(super) last: usize,
}

pub(super) struct Line<'a> {
    pub(super) rest: &'a str,
    pub(super) given: Option<Lines>,
}

pub(super) fn number(text: &str) -> (Option<usize>, &str) {
    let end = text
        .find(|letter: char| !letter.is_ascii_digit())
        .unwrap_or(text.len());
    (text[..end].parse().ok(), &text[end..])
}

impl Engine {
    pub(super) fn address<'a>(
        &self,
        text: &'a str,
        sheet: &Sheet,
    ) -> Option<(Option<usize>, &'a str)> {
        let last = sheet.len() - 1;
        let (mut line, mut rest) = match number(text) {
            (Some(line), rest) => (Some(line.saturating_sub(1)), rest),
            (None, _) => match text.chars().next() {
                Some('.') => (Some(sheet.cursor.line), &text[1..]),
                Some('$') => (Some(last), &text[1..]),
                Some('\'') => {
                    let name = text[1..].chars().next()?;
                    let spot = self.marks.get(&name)?;
                    (Some(spot.line), &text[1 + name.len_utf8()..])
                }
                Some(sign @ ('/' | '?')) => {
                    let (pattern, rest) = match text[1..].split_once(sign) {
                        Some(parts) => parts,
                        None => (&text[1..], ""),
                    };
                    let forward = sign == '/';
                    let search = Search::typed(pattern, forward)?;
                    let hit = search.next(sheet, sheet.cursor, forward)?;
                    (Some(hit.from.line), rest)
                }
                _ => (None, text),
            },
        };
        while let Some(sign) = rest.chars().next().filter(|sign| matches!(sign, '+' | '-')) {
            let (by, after) = number(&rest[1..]);
            let by = by.unwrap_or(1);
            let from = line.unwrap_or(sheet.cursor.line);
            line = Some(match sign {
                '+' => from + by,
                _ => from.saturating_sub(by),
            });
            rest = after;
        }
        Some((line.map(|line| line.min(last)), rest))
    }

    pub(super) fn read_lines<'a>(&self, text: &'a str, sheet: &Sheet) -> Option<Line<'a>> {
        let text = text.trim_start_matches([' ', ':']);
        if let Some(rest) = text.strip_prefix('%') {
            let given = Some(Lines {
                first: 0,
                last: sheet.len() - 1,
            });
            let rest = rest.trim_start();
            return Some(Line { rest, given });
        }
        let (first, mut rest) = self.address(text, sheet)?;
        let mut given = first.map(|line| Lines {
            first: line,
            last: line,
        });
        while let Some(after) = rest.strip_prefix([',', ';']) {
            let (next, after) = self.address(after.trim_start(), sheet)?;
            let here = sheet.cursor.line;
            given = Some(Lines {
                first: given.map_or(here, |lines| lines.last),
                last: next.unwrap_or(here),
            });
            rest = after;
        }
        let given = given.map(|lines| Lines {
            first: lines.first.min(lines.last),
            last: lines.first.max(lines.last),
        });
        let rest = rest.trim_start();
        Some(Line { rest, given })
    }
}

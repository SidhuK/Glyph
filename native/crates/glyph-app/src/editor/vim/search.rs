use regex::{Regex, RegexBuilder};

use super::sheet::{Sheet, Spot, byte_at, width};

#[derive(Clone, Debug)]
pub struct Search {
    pub pattern: String,
    pub any_case: bool,
    pub forward: bool,
    regex: Regex,
}

pub struct Hit {
    pub from: Spot,
    pub to: Spot,
}

pub fn compile(pattern: &str, any_case: bool) -> Option<Regex> {
    RegexBuilder::new(pattern)
        .case_insensitive(any_case)
        .build()
        .ok()
}

pub fn is_any_case(pattern: &str) -> bool {
    !pattern.chars().any(char::is_uppercase)
}

impl Search {
    pub fn typed(pattern: &str, forward: bool) -> Option<Self> {
        Self::new(pattern.to_owned(), is_any_case(pattern), forward)
    }

    pub fn word(word: &str, whole: bool, forward: bool) -> Option<Self> {
        let escaped = regex::escape(word);
        let named = word.starts_with(|letter: char| letter.is_alphanumeric() || letter == '_');
        let pattern = match whole && named {
            true => format!(r"\b{escaped}\b"),
            false => escaped,
        };
        Self::new(pattern, true, forward)
    }

    pub fn towards(self, forward: bool) -> Self {
        Self { forward, ..self }
    }

    fn new(pattern: String, any_case: bool, forward: bool) -> Option<Self> {
        let regex = compile(&pattern, any_case)?;
        Some(Self {
            pattern,
            any_case,
            forward,
            regex,
        })
    }

    fn hits(&self, sheet: &Sheet, line: usize) -> Vec<Hit> {
        let text = sheet.line(line);
        let spot = |byte: usize| Spot::new(line, width(&text[..byte]));
        self.regex
            .find_iter(text)
            .map(|found| Hit {
                from: spot(found.start()),
                to: spot(found.end()),
            })
            .collect()
    }

    pub fn hit_at(&self, sheet: &Sheet, spot: Spot) -> Option<Hit> {
        let hits = self.hits(sheet, spot.line).into_iter();
        let mut around = hits.filter(|hit| hit.from <= spot && spot < hit.to);
        around.next()
    }

    pub fn next(&self, sheet: &Sheet, from: Spot, forward: bool) -> Option<Hit> {
        let len = sheet.len();
        (0..=len).find_map(|step| {
            let line = match forward {
                true => (from.line + step) % len,
                false => (from.line + len - step % len) % len,
            };
            let beyond = |hit: &Hit| match (step == 0, step == len, forward) {
                (true, _, true) => hit.from > from,
                (true, _, false) => hit.from < from,
                (_, true, true) => hit.from <= from,
                (_, true, false) => hit.from >= from,
                _ => true,
            };
            let mut hits = self.hits(sheet, line).into_iter().filter(beyond);
            match forward {
                true => hits.next(),
                false => hits.next_back(),
            }
        })
    }

    pub fn matches(&self, text: &str) -> bool {
        self.regex.is_match(text)
    }
}

pub fn word_text(sheet: &Sheet, line: usize, (start, end): (usize, usize)) -> String {
    let text = sheet.line(line);
    text[byte_at(text, start)..byte_at(text, end)].to_owned()
}

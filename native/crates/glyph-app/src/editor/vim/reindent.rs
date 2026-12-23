use std::ops::RangeInclusive;

use super::{
    operate::STEP,
    sheet::{Sheet, Spot, indent_of, width},
};

const BRACED: [&str; 32] = [
    "js",
    "javascript",
    "jsx",
    "mjs",
    "cjs",
    "ts",
    "typescript",
    "tsx",
    "json",
    "jsonc",
    "json5",
    "java",
    "c",
    "h",
    "cpp",
    "c++",
    "cc",
    "cs",
    "csharp",
    "c#",
    "go",
    "golang",
    "rust",
    "rs",
    "css",
    "scss",
    "less",
    "php",
    "kotlin",
    "kt",
    "scala",
    "dart",
];
const PLAIN: [&str; 6] = ["json", "jsonc", "json5", "css", "scss", "less"];
const LEADS_ON: [&str; 4] = [".", "?", "&&", "||"];
const TRAILS_ON: [&str; 8] = ["=", "+", "-", "*", "&&", "||", "?", "=>"];
const HEADS: [&str; 4] = ["if", "for", "while", "else"];

struct Frame {
    indent: usize,
    aligned: Option<usize>,
    is_switch: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Inside {
    Code,
    Comment,
    Template,
}

struct Reindent<'a> {
    language: &'a str,
    base: usize,
    frames: Vec<Frame>,
    inside: Inside,
    statement: usize,
    goes_on: bool,
}

fn starts_word(text: &str, word: &str) -> bool {
    let rest = text.strip_prefix(word);
    rest.is_some_and(|rest| !rest.starts_with(|letter: char| letter.is_alphanumeric()))
}

impl Reindent<'_> {
    fn wanted(&self, text: &str) -> usize {
        let frame = self.frames.last();
        let inner = match frame {
            None => self.base,
            Some(frame) if text.starts_with(['}', ']', ')']) => frame.indent,
            Some(Frame {
                aligned: Some(column),
                ..
            }) => *column,
            Some(frame) if frame.is_switch => {
                let is_case = starts_word(text, "case") || starts_word(text, "default");
                frame.indent + STEP.len() * if is_case { 1 } else { 2 }
            }
            Some(frame) => frame.indent + STEP.len(),
        };
        let leads_on =
            LEADS_ON.iter().any(|sign| text.starts_with(sign)) && !text.starts_with("..");
        let is_plain = PLAIN.contains(&self.language);
        match !is_plain && (self.goes_on || leads_on) && !text.starts_with(['{', '}', ']', ')']) {
            true => self.statement + STEP.len(),
            false => inner,
        }
    }

    fn read(&mut self, text: &str, indent: usize) {
        let letters: Vec<char> = text.chars().collect();
        let mut code = String::new();
        let mut at = 0;
        while at < letters.len() {
            let (letter, next) = (letters[at], letters.get(at + 1).copied());
            at += 1;
            match (self.inside, letter) {
                (Inside::Comment, '*') if next == Some('/') => {
                    self.inside = Inside::Code;
                    at += 1;
                }
                (Inside::Comment, _) => {}
                (Inside::Template, '\\') => at += 1,
                (Inside::Template, '`') => self.inside = Inside::Code,
                (Inside::Template, _) => {}
                (Inside::Code, '/') if next == Some('*') => {
                    self.inside = Inside::Comment;
                    at += 1;
                }
                (Inside::Code, '/') if next == Some('/') && self.language != "css" => break,
                (Inside::Code, '`') => {
                    self.inside = Inside::Template;
                    code.push('`');
                }
                (Inside::Code, quote @ ('"' | '\'')) => {
                    code.push(quote);
                    at = self.after_text(&letters, at, quote);
                }
                (Inside::Code, '{' | '[' | '(') => {
                    let rest = &letters[at..];
                    let first = rest.iter().position(|letter| !letter.is_whitespace());
                    let first = first.filter(|first| rest[*first] != '/');
                    self.frames.push(Frame {
                        indent,
                        aligned: first.map(|first| indent + at + first),
                        is_switch: letter == '{' && starts_word(code.trim_start(), "switch"),
                    });
                    code.push(letter);
                }
                (Inside::Code, '}' | ']' | ')') => {
                    self.frames.pop();
                    code.push(letter);
                }
                (Inside::Code, letter) => code.push(letter),
            }
        }
        let code = code.trim();
        if code.is_empty() {
            return;
        }
        let trails_on = TRAILS_ON.iter().any(|sign| code.ends_with(sign));
        let is_counter = code.ends_with("++") || code.ends_with("--");
        let is_head = HEADS.iter().any(|head| starts_word(code, head))
            && (code.ends_with(')') || code.ends_with("else"));
        let continues = std::mem::replace(&mut self.goes_on, (trails_on && !is_counter) || is_head);
        let leads_on = LEADS_ON.iter().any(|sign| code.starts_with(sign));
        if !continues && !leads_on {
            self.statement = indent;
        }
    }

    fn after_text(&self, letters: &[char], from: usize, quote: char) -> usize {
        if quote == '\'' && matches!(self.language, "rust" | "rs") {
            let end = from
                + if letters.get(from) == Some(&'\\') {
                    2
                } else {
                    1
                };
            return match letters.get(end) {
                Some('\'') => end + 1,
                _ => from,
            };
        }
        let mut at = from;
        while at < letters.len() {
            match letters[at] {
                '\\' => at += 2,
                letter if letter == quote => return at + 1,
                _ => at += 1,
            }
        }
        letters.len()
    }
}

struct Fence<'a> {
    sign: &'a str,
    indent: usize,
    language: &'a str,
}

fn fence(line: &str) -> Option<Fence<'_>> {
    let text = line.trim_start_matches([' ', '\t']);
    let letter = text
        .chars()
        .next()
        .filter(|letter| matches!(letter, '`' | '~'))?;
    let sign = &text[..text.len() - text.trim_start_matches(letter).len()];
    let info = text[sign.len()..].trim();
    (sign.len() >= 3 && !(letter == '`' && info.contains('`'))).then(|| Fence {
        sign,
        indent: width(indent_of(line)),
        language: info.split([' ', '{', ',']).next().unwrap_or_default(),
    })
}

fn blocks(sheet: &Sheet) -> Vec<(usize, usize, usize, String)> {
    let mut blocks = Vec::new();
    let mut open: Option<(usize, Fence)> = None;
    for line in 0..sheet.len() {
        let found = fence(sheet.line(line));
        match (&open, found) {
            (None, found) => open = found.map(|found| (line, found)),
            (Some((start, fence)), Some(end)) => {
                if end.sign.starts_with(fence.sign) && end.language.is_empty() {
                    blocks.push((
                        *start + 1,
                        line,
                        fence.indent,
                        fence.language.to_lowercase(),
                    ));
                    open = None;
                }
            }
            (Some(_), None) => {}
        }
    }
    if let Some((start, fence)) = open {
        blocks.push((
            start + 1,
            sheet.len(),
            fence.indent,
            fence.language.to_lowercase(),
        ));
    }
    blocks
}

pub fn reindent(lines: RangeInclusive<usize>, sheet: &mut Sheet) {
    let first = *lines.start();
    for (start, end, base, language) in blocks(sheet) {
        if start > *lines.end() || end <= first || !BRACED.contains(&language.as_str()) {
            continue;
        }
        let mut reader = Reindent {
            language: &language,
            base,
            frames: Vec::new(),
            inside: Inside::Code,
            statement: base,
            goes_on: false,
        };
        for line in start..end {
            let old = sheet.line(line).to_owned();
            let text = old.trim_start().to_owned();
            let mut indent = width(indent_of(&old));
            if lines.contains(&line) && reader.inside == Inside::Code {
                if text.is_empty() {
                    if !old.is_empty() {
                        sheet.rewrite(line..line + 1, vec![String::new()]);
                    }
                    continue;
                }
                let wanted = reader.wanted(&text);
                if wanted != indent {
                    indent = wanted;
                    let new = [" ".repeat(indent), text.clone()].concat();
                    sheet.rewrite(line..line + 1, vec![new]);
                }
            }
            reader.read(&text, indent);
        }
    }
    sheet.cursor = Spot::new(first, sheet.first_text(first));
}

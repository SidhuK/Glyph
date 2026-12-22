use std::{ops::Range, sync::LazyLock};

use regex::Regex;

static TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|[^\p{L}\p{M}\p{N}_/#])(#[\p{L}\p{N}_][\p{L}\p{M}\p{N}_/-]*)")
        .expect("valid tag pattern")
});
static PERSON: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|[^A-Za-z0-9_.-])(@[A-Za-z0-9_][A-Za-z0-9_-]*)").expect("valid person pattern")
});

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    Tag,
    Person,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub bytes: Range<usize>,
}

pub fn is_hex_color(name: &str) -> bool {
    matches!(name.len(), 3 | 4 | 6 | 8)
        && name.chars().all(|digit| digit.is_ascii_hexdigit())
        && name.contains(|digit: char| digit.is_ascii_digit())
        && name.contains(|digit: char| digit.is_ascii_alphabetic())
}

pub fn split_tag(tag: &str) -> (&str, &str) {
    let name = tag.trim_start_matches('#');
    name.split_at(name.rfind('/').map_or(0, |slash| slash + 1))
}

fn found(pattern: &Regex, kind: TokenKind, text: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut at = 0;
    while let Some(captures) = pattern.captures_at(text, at) {
        let Some(token) = captures.get(1) else {
            break;
        };
        at = token.end();
        if kind == TokenKind::Person || !is_hex_color(&token.as_str()[1..]) {
            tokens.push(Token {
                kind,
                bytes: token.range(),
            });
        }
    }
    tokens
}

pub fn tokens_in(text: &str, people: bool) -> Vec<Token> {
    let mut tokens = if text.contains('#') {
        found(&TAG, TokenKind::Tag, text)
    } else {
        Vec::new()
    };
    if people && text.contains('@') {
        tokens.extend(found(&PERSON, TokenKind::Person, text));
        tokens.sort_by_key(|token| token.bytes.start);
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(text: &str) -> Vec<&str> {
        tokens_in(text, true)
            .into_iter()
            .map(|token| &text[token.bytes])
            .collect()
    }

    #[test]
    fn finds_tags_and_people_at_word_edges() {
        assert_eq!(
            texts("#a #b/c, x#no (#d) @sam a@b.c ##e"),
            ["#a", "#b/c", "#d", "@sam"]
        );
    }

    #[test]
    fn hex_colours_are_not_tags() {
        assert_eq!(texts("#ff00aa #fff #123 #a1b"), ["#fff", "#123"]);
    }

    #[test]
    fn splits_the_folder_from_the_leaf() {
        assert_eq!(split_tag("#a/b/c"), ("a/b/", "c"));
    }
}

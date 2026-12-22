use std::sync::LazyLock;

use fancy_regex::Regex;

const PATTERNS: [&str; 10] = [
    r"(?m)^\s{0,3}#{1,6}\s+\S",
    r"(?m)^\s{0,3}[-+*]\s+\S",
    r"(?m)^\s{0,3}\d+[.)]\s+\S",
    r"(?m)^\s{0,3}>\s*\S",
    r"(^|\n)\s*(```|~~~)[^\n]*\n(?:[\s\S]*?\n)?\s*\2\s*(?=\n|$)",
    r"!?\[[^\]\n]+\]\([^)]+\)",
    r"\[\[[^\[\]\n]+\]\]",
    r"(?m)(^|[\s(\[{>])`[^`\n]+`(?=$|[\s)\]},.!?:;])",
    r"(?m)(^|[\s(\[{>])(?:\*\*[^*\n]+\*\*|__[^_\n]+__|~~[^~\n]+~~|\*[^*\n]+\*|_[^_\n]+_)(?=$|[\s)\]},.!?:;])",
    r"\|[^\n]*\n\s*\|?\s*:?-{3,}:?\s*(?:\|\s*:?-{3,}:?\s*)*\|?\s*(?=\n|$)",
];

static MARKDOWN: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    PATTERNS
        .iter()
        .map(|pattern| Regex::new(pattern).expect("markdown paste pattern compiles"))
        .collect()
});

pub fn looks_like_markdown(pasted: &str) -> bool {
    let text = pasted.replace("\r\n", "\n").replace('\r', "\n");
    let text = text.trim();
    !text.is_empty()
        && MARKDOWN
            .iter()
            .any(|pattern| pattern.is_match(text).unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_blocks() {
        for text in [
            "# Heading",
            "- bullet",
            "1. ordered",
            "- [x] task",
            "> quote",
            "> [!NOTE]\n> Callout",
            "```\n```",
            "```ts\nconst answer = 42;\n```",
            "| Name |\n| --- |",
            "Name | Role\n--- | ---",
            "| Name | Role |\n| --- | --- |\n| Ada | Eng |",
        ] {
            assert!(looks_like_markdown(text), "{text}");
        }
    }

    #[test]
    fn detects_inline_markdown() {
        for text in [
            "Use **bold** text",
            "Use *italic* text",
            "Use ~~done~~ text",
            "Use `code` here",
            "Read [Glyph](https://example.com)",
            "![Diagram](https://example.com/diagram.png)",
            "Jump to [[Daily Note]]",
        ] {
            assert!(looks_like_markdown(text), "{text}");
        }
    }

    #[test]
    fn ignores_ordinary_prose() {
        for text in [
            "This is regular pasted text with no formatting syntax at all.",
            "Budget is 1.5x higher than last quarter.",
            "",
        ] {
            assert!(!looks_like_markdown(text), "{text}");
        }
    }
}

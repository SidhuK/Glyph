use std::sync::LazyLock;

use glyph_core::note_text::preview::inline_markdown_text;
use regex::Regex;

fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("preview pattern compiles")
}

static EMBED: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"!\[\[[^\]]*\]\]|!\[[^\]]*\]\((?:[^()\\]|\\.)*\)"));

static PREFIXES: LazyLock<[Regex; 4]> = LazyLock::new(|| {
    [
        r"^#{1,6}\s+",
        r"^>\s?",
        r"^(?:[-*+]|\d+\.)(?:\s+|$)",
        r"^\[(?: |x|X)\](?:\s+|$)",
    ]
    .map(pattern)
});

fn plain_line(line: &str) -> Option<String> {
    let line = EMBED.replace_all(line, "");
    let line = PREFIXES
        .iter()
        .fold(line.trim().to_owned(), |line, prefix| {
            prefix.replace(&line, "").into_owned()
        });
    Some(inline_markdown_text(&line)).filter(|line| !line.is_empty())
}

pub(super) fn preview_text(preview: &str) -> String {
    let lines: Vec<_> = preview.split(['\n', '\r']).filter_map(plain_line).collect();
    lines.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_marks_and_embeds_are_left_out() {
        let preview = "## Plan\r\n\n![[photo.png]]\n> quoted **word**\n- [x] done\n- [ ]\n1. first ![a](b.png)";
        assert_eq!(preview_text(preview), "Plan quoted word done first");
        assert_eq!(preview_text("![[photo.png]]\n---").trim(), "---");
    }
}

use std::sync::LazyLock;

use glyph_core::note_text::{
    code_fence::CodeFenceTracker,
    headings::{heading_for_anchor, note_headings},
    split_yaml_frontmatter,
};
use regex::Regex;

static BLOCK_ID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|[ \t]+)\^([A-Za-z0-9-]+)[ \t]*$").expect("valid block id pattern")
});
static ITEM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*(?:[-*+]|\d+[.)])\s").expect("valid list item pattern"));

fn section(body: &str, anchor: &str) -> Option<String> {
    let headings = note_headings(body);
    let start = heading_for_anchor(&headings, anchor)?;
    let end = headings
        .iter()
        .find(|heading| heading.offset > start.offset && heading.level <= start.level)
        .map_or(body.len(), |heading| heading.offset);
    Some(body[start.offset..end].to_owned())
}

fn block_id(line: &str) -> Option<&str> {
    let found = BLOCK_ID.captures(line)?;
    found.get(1).map(|id| id.as_str())
}

fn marked_block(body: &str, id: &str) -> Option<String> {
    let lines: Vec<&str> = body.lines().collect();
    let mut fence = CodeFenceTracker::default();
    let marked = lines
        .iter()
        .position(|line| !fence.is_code_line(line) && block_id(line) == Some(id))?;
    let line = lines[marked];
    if ITEM.is_match(line) {
        return Some(line.to_owned());
    }
    let alone = line.trim_start().starts_with('^');
    let mut last = marked;
    if alone {
        last = lines[..marked]
            .iter()
            .rposition(|line| !line.trim().is_empty())?;
    }
    let first = lines[..last]
        .iter()
        .rposition(|line| line.trim().is_empty())
        .map_or(0, |blank| blank + 1);
    Some(lines[first..=last].join("\n"))
}

fn without_block_ids(text: &str) -> String {
    let mut fence = CodeFenceTracker::default();
    let lines = text.lines().map(|line| {
        if fence.is_code_line(line) {
            line.to_owned()
        } else {
            BLOCK_ID.replace(line, "").into_owned()
        }
    });
    lines.collect::<Vec<_>>().join("\n")
}

pub fn passage(text: &str, target: &str) -> Option<String> {
    let body = split_yaml_frontmatter(text).1;
    let anchor = target.split_once('#').map_or("", |(_, anchor)| anchor);
    let found = match anchor.strip_prefix('^') {
        Some(id) => marked_block(&body, id)?,
        None if anchor.is_empty() => body,
        None => section(&body, anchor)?,
    };
    Some(without_block_ids(&found).trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::passage;

    const NOTE: &str = "---\na: 1\n---\n# One\nfirst\nline ^p1\n\n## Two\n- a ^i1\n- b\n\n| x |\n| - |\n\n^t1\n\n# Three\nend";

    #[test]
    fn embeds_show_the_part_they_name() {
        assert_eq!(
            passage(NOTE, "N#Two").unwrap(),
            "## Two\n- a\n- b\n\n| x |\n| - |"
        );
        assert_eq!(passage(NOTE, "N#^p1").unwrap(), "# One\nfirst\nline");
        assert_eq!(passage(NOTE, "N#^i1").unwrap(), "- a");
        assert_eq!(passage(NOTE, "N#^t1").unwrap(), "| x |\n| - |");
        assert!(passage(NOTE, "N").unwrap().starts_with("# One"));
        assert_eq!(passage(NOTE, "N#Four"), None);
    }
}

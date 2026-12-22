use crate::notes::frontmatter::split_frontmatter;

#[derive(Clone, Copy)]
struct Fence {
    marker: char,
    length: usize,
}

pub(crate) struct MarkdownLine<'a> {
    pub start: usize,
    pub indent: usize,
    pub text: &'a str,
    pub blank: bool,
    pub nested: bool,
    pub content: bool,
}

fn fence_marker(line: &str) -> Option<Fence> {
    let trimmed = line.trim_start();
    let marker = trimmed.chars().next()?;
    let length = trimmed.chars().take_while(|ch| *ch == marker).count();
    if !matches!(marker, '`' | '~') || length < 3 {
        return None;
    }
    Some(Fence { marker, length })
}

fn closes_fence(line: &str, fence: Fence) -> bool {
    let Some(candidate) = fence_marker(line) else {
        return false;
    };
    candidate.marker == fence.marker
        && candidate.length >= fence.length
        && line.trim_start()[candidate.length..].trim().is_empty()
}

pub(crate) fn markdown_lines(markdown: &str) -> Vec<MarkdownLine<'_>> {
    let (_, body) = split_frontmatter(markdown);
    let body_start = markdown.len() - body.len();
    let mut lines = Vec::new();
    let mut offset = 0usize;
    let mut fence = None;
    let mut in_comment = false;
    for segment in markdown.split_inclusive('\n') {
        let start = offset;
        offset += segment.len();
        let text = segment.strip_suffix('\n').unwrap_or(segment);
        let text = text.strip_suffix('\r').unwrap_or(text);
        let mut line = MarkdownLine {
            start,
            indent: text.len() - text.trim_start_matches([' ', '\t']).len(),
            text,
            blank: text.trim().is_empty(),
            nested: true,
            content: false,
        };
        if start < body_start {
        } else if let Some(open) = fence {
            if closes_fence(text, open) {
                fence = None;
            }
        } else if in_comment {
            in_comment = !text.contains("-->");
        } else if let Some(open) = fence_marker(text) {
            fence = Some(open);
            line.nested = false;
        } else if let Some(comment) = text.trim_start().strip_prefix("<!--") {
            in_comment = !comment.contains("-->");
            line.nested = false;
        } else {
            line.nested = false;
            line.content = true;
        }
        lines.push(line);
    }
    lines
}

pub(crate) fn block_end(lines: &[MarkdownLine<'_>], index: usize, markdown_len: usize) -> usize {
    let indent = lines[index].indent;
    lines[index + 1..]
        .iter()
        .find(|line| !line.nested && !line.blank && line.indent <= indent)
        .map_or(markdown_len, |line| line.start)
}

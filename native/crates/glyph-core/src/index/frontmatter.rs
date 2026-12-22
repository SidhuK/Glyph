use crate::notes::frontmatter as notes_frontmatter;

pub fn split_frontmatter(markdown: &str) -> (&str, &str) {
    match notes_frontmatter::split_frontmatter(markdown) {
        (Some(yaml), body) => (yaml, body),
        (None, body) => ("", body),
    }
}

pub fn preview_from_markdown(markdown: &str) -> String {
    let (_yaml, body) = split_frontmatter(markdown);
    let body = body.trim();
    if body.is_empty() {
        return String::new();
    }

    let mut out = String::new();
    let mut has_more = false;
    for (count, line) in body.lines().enumerate() {
        if count >= 20 {
            has_more = true;
            break;
        }
        if count > 0 {
            out.push('\n');
        }
        out.push_str(line);
    }
    if has_more {
        out.push('\n');
        out.push('…');
    }

    out
}

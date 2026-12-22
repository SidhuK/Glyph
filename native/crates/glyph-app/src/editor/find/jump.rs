use std::ops::Range;

use glyph_core::notes::frontmatter::split_frontmatter;

fn occurrences(text: &str, query: &str) -> Vec<Range<usize>> {
    let text: Vec<char> = text.chars().flat_map(char::to_lowercase).collect();
    let query: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    let mut found = Vec::new();
    if query.is_empty() {
        return found;
    }
    let mut at = 0;
    while at + query.len() <= text.len() {
        if text[at..at + query.len()] == query[..] {
            found.push(at..at + query.len());
            at += query.len();
        } else {
            at += 1;
        }
    }
    found
}

fn link_destinations(text: &str) -> Vec<Range<usize>> {
    let text: Vec<char> = text.chars().flat_map(char::to_lowercase).collect();
    let mut found = Vec::new();
    let mut at = 0;
    while at + 1 < text.len() {
        if text[at] != ']' || text[at + 1] != '(' {
            at += 1;
            continue;
        }
        let from = at + 2;
        let mut depth = 1;
        at = from;
        while at < text.len() && depth > 0 {
            match text[at] {
                '\\' => at += 1,
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            at += 1;
        }
        if depth == 0 {
            found.push(from..at - 1);
        }
    }
    found
}

pub fn raw_match(markdown: &str, query: &str, seen: usize) -> usize {
    let body = split_frontmatter(markdown).1;
    let head = &markdown[..markdown.len() - body.len()];
    let hidden = link_destinations(body);
    let shown = occurrences(body, query).into_iter().enumerate();
    let mut shown = shown.filter(|(_, hit)| {
        !hidden
            .iter()
            .any(|link| hit.start < link.end && link.start < hit.end)
    });
    match shown.nth(seen) {
        Some((index, _)) => index + occurrences(head, query).len(),
        None => seen,
    }
}

#[cfg(test)]
mod tests {
    use super::raw_match;

    #[test]
    fn hits_in_front_matter_and_link_addresses_are_counted_in() {
        let note = "---\ntitle: plan\n---\n[a](plan) Plan and plan";
        assert_eq!(raw_match(note, "plan", 0), 2);
        assert_eq!(raw_match(note, "plan", 1), 3);
        assert_eq!(raw_match(note, "plan", 9), 9);
    }
}

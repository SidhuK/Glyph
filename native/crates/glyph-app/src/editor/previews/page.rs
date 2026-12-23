use std::sync::LazyLock;

use markraft_core::kind::Codecs as _;
use regex::Regex;

use crate::{editor::text::NoteCodecs, t};

static ACTIVE: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?i)<(script|style|link|iframe|object|embed)\b").ok());

static REMOTE: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r#"(?i)<img\b[^>]*\bsrc\s*=\s*["']?\s*https?:[^>]*>"#).ok());

pub fn runs_code(source: &str) -> bool {
    ACTIVE
        .as_ref()
        .is_some_and(|pattern| pattern.is_match(source))
}

fn unreadable() -> String {
    t!("editor:htmlPreview.unreadable").to_string()
}

pub fn page_markdown(source: &str) -> Result<String, String> {
    let local = match REMOTE.as_ref() {
        Some(pattern) => pattern.replace_all(source, ""),
        None => return Err(unreadable()),
    };
    let codecs = NoteCodecs::default();
    codecs
        .from_html(&local)
        .and_then(|slice| codecs.to_markup(&slice))
        .ok_or_else(unreadable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_keeps_its_words_and_loses_its_scripts() {
        let page =
            "<h1>Hi</h1><p>a <b>b</b></p><script>alert(1)</script><img src=\"https://x.y/a.png\">";
        assert_eq!(page_markdown(page).unwrap().trim(), "# Hi\n\na **b**");
        assert!(runs_code(page));
        assert!(!runs_code("<p>scripted</p>"));
    }
}

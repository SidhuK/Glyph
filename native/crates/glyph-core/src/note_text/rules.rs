use fancy_regex::Regex;

pub(crate) fn apply_rules(text: &str, rules: &[(Regex, &'static str)]) -> String {
    rules.iter().fold(
        text.to_string(),
        |text, (pattern, replacement)| match pattern.try_replacen(&text, 0, *replacement) {
            Ok(replaced) => replaced.into_owned(),
            Err(error) => {
                tracing::warn!(%error, length = text.len(), "a text is too long to be cleaned");
                text
            }
        },
    )
}

#[cfg(test)]
mod tests {
    use crate::{note_text::inline_markdown_text, tasks::title::strip_inline_markdown};

    #[test]
    fn a_text_too_long_for_a_pattern_is_kept() {
        let long = "word ".repeat(300_000);
        assert_eq!(strip_inline_markdown(&long), long);
        assert_eq!(inline_markdown_text(&long), long[..4_000].trim());
    }
}

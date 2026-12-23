use std::borrow::Cow;

use fancy_regex::Regex;

pub(crate) fn replace_each(text: String, rules: &[(Regex, &'static str)]) -> String {
    rules.iter().fold(text, |text, (pattern, replacement)| {
        let replaced = match pattern.try_replacen(&text, 0, *replacement) {
            Ok(Cow::Owned(replaced)) => Some(replaced),
            Ok(Cow::Borrowed(_)) => None,
            Err(error) => {
                tracing::debug!(%error, "a text is too long for its markup to be taken out");
                None
            }
        };
        replaced.unwrap_or(text)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_that_is_too_long_stays_as_it_is() {
        let rules = [(Regex::new(r"(\*|_)(.*?)\1").unwrap(), "$2")];
        assert_eq!(replace_each("a *b* c".to_string(), &rules), "a b c");
        let long = "word ".repeat(300_000);
        assert_eq!(replace_each(long.clone(), &rules), long);
    }
}

use gpui::SharedString;

use crate::i18n::translate;

pub const LANGUAGES: [&str; 13] = [
    "plaintext",
    "bash",
    "javascript",
    "typescript",
    "json",
    "markdown",
    "mermaid",
    "python",
    "rust",
    "html",
    "svg",
    "xml",
    "yaml",
];

pub fn known_language(language: &str) -> Option<&'static str> {
    let name = language.trim().to_ascii_lowercase();
    let name = match name.as_str() {
        "" | "text" | "txt" => "plaintext",
        "shell" | "sh" | "zsh" => "bash",
        "cjs" | "js" | "jsx" | "mjs" => "javascript",
        "md" => "markdown",
        "py" => "python",
        "ts" | "tsx" => "typescript",
        "yml" => "yaml",
        name => name,
    };
    LANGUAGES.into_iter().find(|known| *known == name)
}

pub fn language_name(id: &str) -> SharedString {
    translate(&format!("editor:codeBlock.languages.{id}"), None, &[])
}

pub fn language_label(language: &str) -> Option<SharedString> {
    match known_language(language) {
        Some("plaintext") => None,
        Some(id) => Some(language_name(id)),
        None => Some(language.to_owned().into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aliases_share_a_language() {
        assert_eq!(known_language("TSX"), Some("typescript"));
        assert_eq!(known_language(""), Some("plaintext"));
        assert_eq!(known_language("go"), None);
        assert_eq!(language_label("go"), Some("go".into()));
        assert_eq!(language_label("text"), None);
    }
}

pub trait UiText {
    fn text(&self, key: &str, values: &[(&str, String)]) -> String;
    fn optional_text(&self, key: &str) -> Option<String>;
    fn list(&self, key: &str) -> Vec<String>;
}

#[cfg(test)]
pub(crate) struct EnglishText;

#[cfg(test)]
impl EnglishText {
    fn value(key: &str) -> Option<serde_json::Value> {
        let (namespace, path) = key.split_once(':')?;
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../src/i18n/locales/en")
            .join(format!("{namespace}.json"));
        let texts: serde_json::Value = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
        texts
            .pointer(&format!("/{}", path.replace('.', "/")))
            .cloned()
    }
}

#[cfg(test)]
impl UiText for EnglishText {
    fn text(&self, key: &str, values: &[(&str, String)]) -> String {
        let text = self
            .optional_text(key)
            .or_else(|| self.optional_text(&format!("{key}_other")))
            .unwrap_or_else(|| key.to_string());
        values.iter().fold(text, |text, (name, value)| {
            text.replace(&format!("{{{{{name}}}}}"), value)
        })
    }

    fn optional_text(&self, key: &str) -> Option<String> {
        Self::value(key)?.as_str().map(str::to_string)
    }

    fn list(&self, key: &str) -> Vec<String> {
        Self::value(key)
            .and_then(|value| serde_json::from_value(value).ok())
            .unwrap_or_default()
    }
}

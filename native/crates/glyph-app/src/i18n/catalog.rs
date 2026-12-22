use std::{collections::HashMap, sync::OnceLock};

use gpui::SharedString;
use serde_json::Value;

use super::Language;

include!(concat!(env!("OUT_DIR"), "/embedded_locales.rs"));

pub const DEFAULT_NAMESPACE: &str = "shell";

#[derive(Default)]
pub struct Catalog {
    texts: HashMap<String, SharedString>,
    lists: HashMap<String, Vec<SharedString>>,
}

impl Catalog {
    pub fn of(language: Language) -> &'static Self {
        static CATALOGS: [OnceLock<Catalog>; Language::ALL.len()] =
            [const { OnceLock::new() }; Language::ALL.len()];
        CATALOGS[language as usize].get_or_init(|| Self::load(language))
    }

    fn load(language: Language) -> Self {
        let mut catalog = Self::default();
        for (code, namespace, json) in LOCALES {
            if *code != language.id() {
                continue;
            }
            let value: Value = serde_json::from_str(json)
                .unwrap_or_else(|error| panic!("locale {code}/{namespace}: {error}"));
            catalog.insert(format!("{namespace}:"), &value);
        }
        catalog
    }

    fn insert(&mut self, path: String, value: &Value) {
        match value {
            Value::Object(entries) => {
                for (key, value) in entries {
                    let separator = if path.ends_with(':') { "" } else { "." };
                    self.insert(format!("{path}{separator}{key}"), value);
                }
            }
            Value::Array(items) => {
                let items = items.iter().filter_map(Value::as_str);
                self.lists
                    .insert(path, items.map(|item| item.to_owned().into()).collect());
            }
            Value::String(text) => {
                self.texts.insert(path, text.clone().into());
            }
            other => panic!("locale value {path} is not text: {other}"),
        }
    }

    pub fn text(&self, key: &str) -> Option<&SharedString> {
        self.texts.get(key)
    }

    pub fn list(&self, key: &str) -> Option<&[SharedString]> {
        self.lists.get(key).map(Vec::as_slice)
    }

    #[cfg(test)]
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.texts.keys().map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_loads_and_has_no_keys_english_lacks() {
        let english = Catalog::of(Language::English);
        assert!(english.keys().count() > 1000);
        for language in Language::ALL {
            let catalog = Catalog::of(language);
            assert!(catalog.keys().count() > 100, "{language:?} is empty");
            let unknown: Vec<&str> = catalog
                .keys()
                .filter(|key| !english.has_key_or_plural(key))
                .collect();
            assert!(unknown.is_empty(), "{language:?}: {unknown:?}");
        }
    }

    impl Catalog {
        fn has_key_or_plural(&self, key: &str) -> bool {
            let base = ["_one", "_few", "_many", "_other"]
                .iter()
                .find_map(|suffix| key.strip_suffix(suffix))
                .unwrap_or(key);
            [key, base, &format!("{base}_other")]
                .iter()
                .any(|key| self.texts.contains_key(*key))
        }
    }
}

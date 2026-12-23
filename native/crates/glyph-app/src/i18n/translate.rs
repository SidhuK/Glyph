use std::sync::atomic::{AtomicUsize, Ordering};

use gpui::{App, SharedString};

use super::{
    Language,
    catalog::{Catalog, DEFAULT_NAMESPACE},
    interpolate::interpolate,
    plural::PluralCategory,
};

static CURRENT: AtomicUsize = AtomicUsize::new(0);

pub fn current_language() -> Language {
    Language::ALL[CURRENT.load(Ordering::Relaxed)]
}

pub fn set_language(language: Language, cx: &mut App) {
    let previous = CURRENT.swap(language as usize, Ordering::Relaxed);
    cx.set_global(language);
    if previous != language as usize {
        cx.refresh_windows();
    }
}

pub fn translate(key: &str, count: Option<i64>, values: &[(&str, String)]) -> SharedString {
    translate_in(current_language(), key, count, values)
}

pub fn translate_optional(key: &str) -> Option<SharedString> {
    let key = qualified(key);
    lookup(current_language(), &key, None)
        .or_else(|| lookup(Language::English, &key, None))
        .cloned()
}

pub fn translate_list(key: &str) -> &'static [SharedString] {
    let key = qualified(key);
    Catalog::of(current_language())
        .list(&key)
        .or_else(|| Catalog::of(Language::English).list(&key))
        .unwrap_or_default()
}

fn qualified(key: &str) -> String {
    if key.contains(':') {
        key.to_owned()
    } else {
        format!("{DEFAULT_NAMESPACE}:{key}")
    }
}

fn lookup(language: Language, key: &str, count: Option<i64>) -> Option<&'static SharedString> {
    let catalog = Catalog::of(language);
    let Some(count) = count else {
        return catalog.text(key);
    };
    let suffix = PluralCategory::of(language, count).suffix();
    let zero = (count == 0).then(|| catalog.text(&format!("{key}_zero")));
    zero.flatten()
        .or_else(|| catalog.text(&format!("{key}{suffix}")))
        .or_else(|| catalog.text(&format!("{key}_other")))
        .or_else(|| catalog.text(key))
}

fn translate_in(
    language: Language,
    key: &str,
    count: Option<i64>,
    values: &[(&str, String)],
) -> SharedString {
    let key = qualified(key);
    let text = lookup(language, &key, count).or_else(|| lookup(Language::English, &key, count));
    let Some(text) = text else {
        tracing::error!(key, "missing translation");
        return key.into();
    };
    if values.is_empty() && count.is_none() {
        return text.clone();
    }
    let mut values = values.to_vec();
    if let Some(count) = count {
        values.push(("count", count.to_string()));
    }
    interpolate(text, &values).into()
}

#[cfg(test)]
pub fn is_known_key(key: &str) -> bool {
    let key = qualified(key);
    lookup(Language::English, &key, None).is_some()
        || lookup(Language::English, &key, Some(2)).is_some()
        || Catalog::of(Language::English).list(&key).is_some()
}

#[cfg(test)]
pub fn is_plural_key(key: &str) -> bool {
    is_known_key(key) && translate_optional(key).is_none() && translate_list(key).is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_the_shell_namespace_by_default() {
        assert_eq!(
            translate_in(Language::English, "sidebar.inbox", None, &[]),
            translate_in(Language::English, "shell:sidebar.inbox", None, &[])
        );
    }

    #[test]
    fn missing_keys_come_back_as_the_key() {
        assert_eq!(
            translate_in(Language::German, "no.such.key", None, &[]),
            "shell:no.such.key"
        );
    }
}

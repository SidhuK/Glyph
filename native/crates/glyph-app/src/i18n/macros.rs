pub trait TranslationValue {
    fn text(&self) -> String;
}

impl<T: ToString> TranslationValue for T {
    fn text(&self) -> String {
        self.to_string()
    }
}

#[macro_export]
macro_rules! t {
    ($key:expr) => {
        $crate::i18n::translate($key, None, &[])
    };
    ($key:expr, count = $count:expr $(, $name:ident = $value:expr)* $(,)?) => {
        $crate::i18n::translate(
            $key,
            Some($count as i64),
            &[$((stringify!($name), $crate::i18n::TranslationValue::text(&$value))),*],
        )
    };
    ($key:expr, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::i18n::translate(
            $key,
            None,
            &[$((stringify!($name), $crate::i18n::TranslationValue::text(&$value))),+],
        )
    };
}

#[cfg(test)]
mod tests {
    use crate::i18n::translate::{is_known_key, is_plural_key};
    use std::{fs, path::Path};

    fn rust_sources(directory: &Path, sources: &mut Vec<String>) {
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                rust_sources(&path, sources);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                sources.push(fs::read_to_string(path).unwrap());
            }
        }
    }

    #[test]
    fn every_literal_key_exists_in_english() {
        let mut sources = Vec::new();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        rust_sources(&root, &mut sources);
        let opening = concat!("t", "!(\"");
        let (mut missing, mut uncounted) = (Vec::new(), Vec::new());
        for source in &sources {
            for (index, _) in source.match_indices(opening) {
                let called_macro = source[..index]
                    .ends_with(|character: char| !character.is_alphanumeric() && character != '_');
                let key = source[index + opening.len()..].split('"').next().unwrap();
                let rest = source[index + opening.len() + key.len() + 1..].trim_start();
                let has_count = rest
                    .strip_prefix(',')
                    .is_some_and(|values| values.trim_start().starts_with("count ="));
                if called_macro && !has_count && is_plural_key(key) {
                    uncounted.push(key.to_owned());
                }
                if called_macro && !is_known_key(key) {
                    missing.push(key.to_owned());
                }
            }
        }
        assert!(missing.is_empty(), "unknown translation keys: {missing:?}");
        assert!(uncounted.is_empty(), "count must come first: {uncounted:?}");
    }
}

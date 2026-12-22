use std::{collections::HashMap, sync::LazyLock};

use serde::Deserialize;

use super::{Language, current_language, plural::PluralCategory};
use crate::assets::embedded;

const UNITS: [(&str, i64); 3] = [
    ("day", 24 * 60 * 60 * 1000),
    ("hour", 60 * 60 * 1000),
    ("minute", 60 * 1000),
];

type Forms = HashMap<String, String>;

#[derive(Deserialize)]
struct UnitWords {
    names: Forms,
    past: Forms,
    future: Forms,
}

static WORDS: LazyLock<HashMap<String, HashMap<String, UnitWords>>> = LazyLock::new(|| {
    let bytes = embedded("relative-times.json").expect("relative times are embedded");
    serde_json::from_slice(bytes).expect("relative times are valid")
});

fn relative_time_in(language: Language, elapsed_ms: i64) -> String {
    let (unit, amount) = UNITS
        .into_iter()
        .find(|(_, length)| elapsed_ms.abs() >= *length)
        .map_or(("minute", 0), |(unit, length)| {
            let distance = -elapsed_ms as f64 / length as f64;
            (unit, (distance + 0.5).floor() as i64)
        });
    let words = &WORDS[language.id()][unit];
    if let Some(name) = words.names.get(&amount.to_string()) {
        return name.clone();
    }
    let forms = if amount < 0 {
        &words.past
    } else {
        &words.future
    };
    let category = PluralCategory::of(language, amount).suffix();
    let form = forms
        .get(category.trim_start_matches('_'))
        .or_else(|| forms.get("other"))
        .map_or("{n}", String::as_str);
    form.replace("{n}", &amount.unsigned_abs().to_string())
}

pub fn relative_time(elapsed_ms: i64) -> String {
    relative_time_in(current_language(), elapsed_ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_relative_times_match_the_web_formats() {
        const DAY: i64 = 24 * 60 * 60 * 1000;
        let cases = [
            (Language::English, 20_000, "this minute"),
            (Language::English, 60_000, "1 minute ago"),
            (Language::English, 3 * 60 * 60 * 1000, "3 hours ago"),
            (Language::English, DAY, "yesterday"),
            (Language::English, 40 * DAY, "40 days ago"),
            (Language::English, -DAY, "tomorrow"),
            (Language::German, 2 * DAY, "vorgestern"),
            (Language::Polish, 3 * DAY, "3 dni temu"),
        ];
        for (language, elapsed, expected) in cases {
            assert_eq!(relative_time_in(language, elapsed), expected);
        }
    }
}

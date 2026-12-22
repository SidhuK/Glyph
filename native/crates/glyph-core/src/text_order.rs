use std::cmp::Ordering;
use std::sync::LazyLock;

use icu_collator::options::{CollatorOptions, Strength};
use icu_collator::preferences::CollationNumericOrdering;
use icu_collator::{Collator, CollatorBorrowed, CollatorPreferences};

static NATURAL: LazyLock<CollatorBorrowed<'static>> = LazyLock::new(|| {
    let mut preferences = CollatorPreferences::default();
    preferences.numeric_ordering = Some(CollationNumericOrdering::True);
    collator(preferences, Strength::Primary)
});

static ALPHABETIC: LazyLock<CollatorBorrowed<'static>> =
    LazyLock::new(|| collator(CollatorPreferences::default(), Strength::Tertiary));

static ALPHABETIC_BASE: LazyLock<CollatorBorrowed<'static>> =
    LazyLock::new(|| collator(CollatorPreferences::default(), Strength::Primary));

fn collator(preferences: CollatorPreferences, strength: Strength) -> CollatorBorrowed<'static> {
    let mut options = CollatorOptions::default();
    options.strength = Some(strength);
    Collator::try_new(preferences, options).expect("the root collation is compiled in")
}

pub fn compare_natural(left: &str, right: &str) -> Ordering {
    NATURAL.compare(left, right)
}

pub fn compare_alphabetic(left: &str, right: &str) -> Ordering {
    ALPHABETIC.compare(left, right)
}

pub fn compare_alphabetic_ignoring_case(left: &str, right: &str) -> Ordering {
    ALPHABETIC_BASE.compare(left, right)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_order_reads_numbers_and_ignores_case_and_accents() {
        let mut names = ["note 10", "Éclair", "Note 2", "eclipse", "_draft"];
        names.sort_by(|left, right| compare_natural(left, right));
        assert_eq!(names, ["_draft", "Éclair", "eclipse", "Note 2", "note 10"]);
        assert_eq!(compare_natural("a", "Á"), Ordering::Equal);
        assert_eq!(compare_alphabetic("a", "A"), Ordering::Less);
        assert_eq!(compare_alphabetic("10", "9"), Ordering::Less);
    }
}

use super::Language;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluralCategory {
    One,
    Few,
    Many,
    Other,
}

impl PluralCategory {
    pub const fn suffix(self) -> &'static str {
        match self {
            Self::One => "_one",
            Self::Few => "_few",
            Self::Many => "_many",
            Self::Other => "_other",
        }
    }

    pub fn of(language: Language, count: i64) -> Self {
        let count = count.unsigned_abs();
        let millions = count != 0 && count.is_multiple_of(1_000_000);
        match language {
            Language::Japanese | Language::Korean => Self::Other,
            Language::English | Language::German if count == 1 => Self::One,
            Language::English | Language::German => Self::Other,
            Language::Spanish if count == 1 => Self::One,
            Language::French | Language::BrazilianPortuguese if count <= 1 => Self::One,
            Language::Spanish | Language::French | Language::BrazilianPortuguese if millions => {
                Self::Many
            }
            Language::Spanish | Language::French | Language::BrazilianPortuguese => Self::Other,
            Language::Polish => Self::polish(count),
        }
    }

    const fn polish(count: u64) -> Self {
        if count == 1 {
            return Self::One;
        }
        let few_units = matches!(count % 10, 2..=4);
        let teen = matches!(count % 100, 12..=14);
        if few_units && !teen {
            Self::Few
        } else {
            Self::Many
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_cldr_categories() {
        let category = PluralCategory::of;
        assert_eq!(category(Language::English, 0), PluralCategory::Other);
        assert_eq!(category(Language::French, 0), PluralCategory::One);
        assert_eq!(category(Language::Japanese, 1), PluralCategory::Other);
        assert_eq!(category(Language::Spanish, 2_000_000), PluralCategory::Many);
        assert_eq!(category(Language::Polish, 1), PluralCategory::One);
        assert_eq!(category(Language::Polish, 22), PluralCategory::Few);
        assert_eq!(category(Language::Polish, 12), PluralCategory::Many);
        assert_eq!(category(Language::Polish, 25), PluralCategory::Many);
    }
}

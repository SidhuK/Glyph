#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Language {
    #[default]
    English,
    Spanish,
    Japanese,
    German,
    French,
    Korean,
    BrazilianPortuguese,
    Polish,
}

impl gpui::Global for Language {}

impl Language {
    pub const ALL: [Self; 8] = [
        Self::English,
        Self::Spanish,
        Self::Japanese,
        Self::German,
        Self::French,
        Self::Korean,
        Self::BrazilianPortuguese,
        Self::Polish,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Spanish => "es",
            Self::Japanese => "ja",
            Self::German => "de",
            Self::French => "fr",
            Self::Korean => "ko",
            Self::BrazilianPortuguese => "pt-BR",
            Self::Polish => "pl",
        }
    }

    pub const fn native_label(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Spanish => "Español",
            Self::Japanese => "日本語",
            Self::German => "Deutsch",
            Self::French => "Français",
            Self::Korean => "한국어",
            Self::BrazilianPortuguese => "Português (Brasil)",
            Self::Polish => "Polski",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|language| language.id() == id)
    }

    pub fn from_locale(locale: &str) -> Option<Self> {
        let locale = locale.replace('_', "-");
        let primary = locale.split(['-', '.']).next()?.to_lowercase();
        Self::ALL.into_iter().find(|language| {
            let id = language.id().split('-').next().unwrap_or_default();
            id == primary
        })
    }
}

pub fn detect_system_language() -> Language {
    sys_locale::get_locales()
        .find_map(|locale| Language::from_locale(&locale))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_system_locales_to_supported_languages() {
        assert_eq!(Language::from_locale("de_AT.UTF-8"), Some(Language::German));
        assert_eq!(
            Language::from_locale("pt-PT"),
            Some(Language::BrazilianPortuguese)
        );
        assert_eq!(Language::from_locale("ja"), Some(Language::Japanese));
        assert_eq!(Language::from_locale("it-IT"), None);
    }
}

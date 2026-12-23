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

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|language| language.id() == id)
    }
}

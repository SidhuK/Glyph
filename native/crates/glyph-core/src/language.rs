use crate::string_enum::string_enum;

string_enum! {
    pub enum AppLanguage {
        En => "en",
        Es => "es",
        Ja => "ja",
        De => "de",
        Fr => "fr",
        Ko => "ko",
        PtBr => "pt-BR",
        Pl => "pl",
    } default En
}

impl AppLanguage {
    pub fn native_label(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Es => "Español",
            Self::Ja => "日本語",
            Self::De => "Deutsch",
            Self::Fr => "Français",
            Self::Ko => "한국어",
            Self::PtBr => "Português (Brasil)",
            Self::Pl => "Polski",
        }
    }
}

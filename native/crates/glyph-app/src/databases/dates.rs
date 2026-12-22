use glyph_core::language::AppLanguage;

use crate::i18n::current_language;

pub fn app_language() -> AppLanguage {
    AppLanguage::parse(current_language().id()).unwrap_or_default()
}

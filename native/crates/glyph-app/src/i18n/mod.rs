mod catalog;
mod interpolate;
mod language;
mod macros;
mod plural;
mod translate;

pub use language::{Language, detect_system_language};
pub use macros::TranslationValue;
pub use translate::{current_language, set_language, translate, translate_list};

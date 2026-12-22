use glyph_core::ui_text::UiText;

use super::translate::{translate, translate_list, translate_optional};

pub struct AppText;

impl UiText for AppText {
    fn text(&self, key: &str, values: &[(&str, String)]) -> String {
        let count = values
            .iter()
            .find(|(name, _)| *name == "count")
            .and_then(|(_, value)| value.parse().ok());
        translate(key, count, values).to_string()
    }

    fn optional_text(&self, key: &str) -> Option<String> {
        translate_optional(key).map(|text| text.to_string())
    }

    fn list(&self, key: &str) -> Vec<String> {
        let texts = translate_list(key).iter();
        texts.map(ToString::to_string).collect()
    }
}

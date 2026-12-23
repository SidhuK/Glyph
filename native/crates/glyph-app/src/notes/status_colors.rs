use std::collections::BTreeMap;

use glyph_core::note_properties::workflow::STATUS;

use crate::theme::TextColor;

#[derive(Clone, Debug, Default)]
pub struct StatusColors(pub(super) BTreeMap<String, String>);

impl StatusColors {
    pub fn of(&self, status: &str) -> Option<TextColor> {
        TextColor::from_id(self.0.get(&STATUS.key(status)?)?)
    }
}

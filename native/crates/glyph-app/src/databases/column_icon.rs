use glyph_core::{
    api::DatabaseColumn,
    databases::icons::{column_icon, icon_option},
};

use crate::assets::IconName;

pub fn icon_named(id: &str) -> IconName {
    icon_option(id)
        .and_then(|option| IconName::from_name(option.icon_key))
        .unwrap_or(IconName::Document)
}

pub fn icon_of(column: &DatabaseColumn) -> IconName {
    icon_named(column_icon(column))
}

#[cfg(test)]
mod tests {
    use glyph_core::databases::icons::ICON_OPTIONS;

    use super::*;

    #[test]
    fn every_column_icon_is_exported() {
        for option in ICON_OPTIONS {
            assert!(
                IconName::from_name(option.icon_key).is_some(),
                "{}",
                option.id
            );
        }
    }
}

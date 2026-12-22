use gpui::SharedString;

use crate::{assets::IconName, i18n::translate};

pub const KINDS: [&str; 7] = [
    "text", "url", "date", "checkbox", "tags", "status", "priority",
];

pub fn known_kind(kind: &str) -> &'static str {
    KINDS
        .into_iter()
        .find(|known| *known == kind)
        .unwrap_or("text")
}

pub fn kind_icon(kind: &str) -> IconName {
    match kind {
        "url" => IconName::Link01Icon,
        "date" => IconName::Calendar03Icon,
        "checkbox" => IconName::CheckmarkBadge01Icon,
        "tags" => IconName::Tag01Icon,
        "status" => IconName::Flag02Icon,
        "priority" => IconName::MediumSignalIcon,
        _ => IconName::TextIcon,
    }
}

pub fn property_icon(key: &str, kind: &str) -> IconName {
    match key.trim().to_lowercase().as_str() {
        "title" => IconName::Heading01Icon,
        "aliases" | "alias" => IconName::QuoteDownIcon,
        "created" => IconName::CalendarAdd01Icon,
        "modified" | "updated" => IconName::Clock01Icon,
        "status" => IconName::Flag02Icon,
        _ => kind_icon(kind),
    }
}

pub fn kind_label(kind: &str) -> SharedString {
    translate(&format!("editor:propertyKind.kinds.{kind}"), None, &[])
}

use glyph_core::palette::{PaletteResult, PaletteResultKind, PaletteScope, PaletteTarget};
use gpui::SharedString;

use crate::t;

pub(super) const fn scope_id(scope: PaletteScope) -> Option<&'static str> {
    match scope {
        PaletteScope::All => None,
        PaletteScope::Commands => Some("commands"),
        PaletteScope::Settings => Some("settings"),
        PaletteScope::Folders => Some("folders"),
        PaletteScope::Tags => Some("tags"),
        PaletteScope::People => Some("people"),
        PaletteScope::Templates => Some("templates"),
    }
}

const fn scope_kind(scope: PaletteScope) -> Option<PaletteResultKind> {
    match scope {
        PaletteScope::All => None,
        PaletteScope::Commands => Some(PaletteResultKind::Command),
        PaletteScope::Settings => Some(PaletteResultKind::Setting),
        PaletteScope::Folders => Some(PaletteResultKind::Folder),
        PaletteScope::Tags => Some(PaletteResultKind::Tag),
        PaletteScope::People => Some(PaletteResultKind::Person),
        PaletteScope::Templates => Some(PaletteResultKind::Template),
    }
}

pub(super) fn group_label(kind: PaletteResultKind) -> SharedString {
    t!(&format!("commandPalette.groups.{kind}"))
}

pub(super) fn scope_label(scope: PaletteScope) -> Option<SharedString> {
    scope_kind(scope).map(group_label)
}

pub(super) fn footer_label(id: &str) -> SharedString {
    t!(&format!("commandPalette.footer.{id}"))
}

pub(super) fn enter_label(result: Option<&PaletteResult>) -> &'static str {
    let Some(result) = result else {
        return "open";
    };
    match (&result.target, result.kind) {
        (_, PaletteResultKind::OpenTab) => "switchTab",
        (_, PaletteResultKind::Note) if result.open_tab.is_some() => "switchTab",
        (PaletteTarget::Command(_), _) => "run",
        (PaletteTarget::Tag(_) | PaletteTarget::Person(_), _) => "showNotes",
        (PaletteTarget::CreateNote(_) | PaletteTarget::CreateFolder, _) => "create",
        (PaletteTarget::AskAi(_), _) => "askAi",
        (PaletteTarget::SearchText(_), _) => "search",
        (PaletteTarget::MoveTo(_), _) => "moveHere",
        _ => "open",
    }
}

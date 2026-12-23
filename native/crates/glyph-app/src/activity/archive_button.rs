use gpui::{AnyElement, App, SharedString, div, prelude::*};

use crate::{
    assets::IconName,
    editor::{ActiveSettings, note_at},
    shell::{ShellContext, register_header_item},
    t,
    ui::{Button, ButtonSize, ButtonVariant, Hinted as _, IconButton, Selectable as _},
};

const AFTER_THE_MODE: i32 = 1;

fn retry_button(context: &ShellContext, error: SharedString) -> AnyElement {
    let files = context.files.clone();
    let retry = Button::new("retry-archive", t!("noteCollections.retry"))
        .variant(ButtonVariant::Ghost)
        .size(ButtonSize::Small)
        .on_click(move |_, _, cx| files.update(cx, |files, cx| files.load_archived(cx)));
    div()
        .id("archive-error")
        .hinted(error)
        .child(retry)
        .into_any_element()
}

fn archive_button(context: &ShellContext, path: &SharedString, cx: &App) -> Option<AnyElement> {
    if ActiveSettings::get(cx).zen || !context.settings(cx).archive.enabled {
        return None;
    }
    note_at(context, path, cx)?;
    let path = path.clone();
    let files = context.files.read(cx);
    let is_known = match files.archived() {
        Some(Err(error)) => return Some(retry_button(context, error.clone())),
        Some(Ok(_)) => true,
        None => false,
    };
    let is_archived = files.is_archived(&path);
    let (icon, hint) = match is_archived {
        true => (
            IconName::ArchiveArrowUpIcon,
            t!("noteCollections.archivedTooltip"),
        ),
        false => (
            IconName::ArchiveArrowDownIcon,
            t!("noteCollections.archive"),
        ),
    };
    let context = context.clone();
    let button = IconButton::new("archive-note", icon)
        .selected(is_archived)
        .disabled(!is_known)
        .hint(hint)
        .on_click(move |_, window, cx| {
            context.set_archived(vec![path.to_string()], !is_archived, window, cx);
        });
    Some(
        div()
            .debug_selector(|| "archive-note".into())
            .child(button)
            .into_any_element(),
    )
}

pub(super) fn init(cx: &mut App) {
    register_header_item(AFTER_THE_MODE, cx, |context, path, _, cx| {
        archive_button(context, path, cx)
    });
}

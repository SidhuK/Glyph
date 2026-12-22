use gpui::{
    AnyElement, App, Div, FontWeight, IntoElement, SharedString, StyledText, div, prelude::*, px,
};

use super::{
    choices::{Choice, matched_text},
    slash::{SlashEntry, SlashItem, Tile},
    trigger::TriggerKind,
};
use crate::{
    assets::IconName,
    t,
    theme::{ActiveTheme as _, TagTone, color::fade},
    ui::{Icon, KeyHint},
};
use glyph_core::rel_path::{is_image_path, is_markdown_path, is_pdf_path, parent_dir};

const TILE: f32 = 22.;

fn emphasized(text: &str, matched: &str, cx: &App) -> StyledText {
    let needle = matched.trim().to_lowercase();
    let lower = text.to_lowercase();
    let start = (!needle.is_empty() && lower.len() == text.len())
        .then(|| lower.find(&needle))
        .flatten();
    let styled = StyledText::new(text.to_owned());
    let Some(start) = start else {
        return styled;
    };
    let bold = gpui::HighlightStyle {
        font_weight: Some(FontWeight::SEMIBOLD),
        color: Some(cx.theme().colors.text_primary),
        ..gpui::HighlightStyle::default()
    };
    styled.with_highlights([(start..start + needle.len(), bold)])
}

fn title(text: &str, matched: &str, cx: &App) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .truncate()
        .child(emphasized(text, matched, cx))
}

fn hint(text: impl Into<SharedString>, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex_none()
        .truncate()
        .text_color(theme.colors.text_tertiary)
        .text_size(theme.scale.text.xs)
        .child(text.into())
}

fn shortcut(text: &'static str, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex_none()
        .px(px(5.))
        .py(px(1.))
        .border_1()
        .border_color(theme.colors.border_default)
        .rounded(px(4.))
        .bg(theme.colors.bg_primary)
        .font_family(theme.fonts.mono.clone())
        .text_color(theme.colors.text_secondary)
        .text_size(theme.scale.text.xs)
        .child(text)
}

fn tile(tile: Tile, active: bool, cx: &App) -> Div {
    let theme = cx.theme();
    let plain = if active {
        theme.colors.text_primary
    } else {
        theme.colors.text_secondary
    };
    div()
        .flex()
        .flex_none()
        .size(px(TILE))
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .text_color(tile.ink.unwrap_or(plain))
        .when_some(tile.fill, |cell, fill| cell.bg(fill))
        .child(tile.glyph.size(theme.scale.icon.md))
}

fn frame(active: bool, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_none()
        .w_full()
        .h(px(super::render::ROW))
        .items_center()
        .gap(px(8.))
        .pl(px(4.))
        .pr(px(8.))
        .rounded(theme.radius.md)
        .cursor_default()
        .when(active, |row| row.bg(theme.colors.bg_hover))
}

fn slash_item(
    item: &SlashItem,
    group: Option<&SharedString>,
    query: &str,
    active: bool,
    cx: &App,
) -> Div {
    frame(active, cx)
        .child(tile(item.tile.clone(), active, cx))
        .child(title(&item.title, query, cx))
        .map(|row| match (item.shortcut, group) {
            (Some(typed), _) => row.child(shortcut(typed, cx)),
            (None, Some(group)) => row.child(hint(group.clone(), cx)),
            (None, None) => row,
        })
}

fn link(icon: IconName, name: &str, place: &str, matched: &str, active: bool, cx: &App) -> Div {
    frame(active, cx)
        .child(tile(icon.into(), active, cx))
        .child(title(name, matched, cx))
        .when(!place.is_empty(), |row| {
            row.child(hint(place.to_owned(), cx).max_w(gpui::relative(0.45)))
        })
}

fn file_icon(path: &str) -> IconName {
    if is_markdown_path(path) {
        IconName::NoteIcon
    } else if is_image_path(path) {
        IconName::FileImage
    } else if is_pdf_path(path) {
        IconName::Pdf01Icon
    } else {
        IconName::File
    }
}

fn note_name(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_suffix(".md").unwrap_or(name)
}

fn tag(name: &str, count: Option<u32>, query: &str, active: bool, cx: &App) -> Div {
    let theme = cx.theme();
    let dot = TagTone::for_name(name).dot(theme);
    let tone = TagTone::for_name(name).resolve(theme);
    let row = frame(false, cx).pl(px(8.)).when(active, |row| {
        row.bg(tone.fill)
            .border_1()
            .border_color(tone.edge)
            .pl(px(7.))
            .pr(px(7.))
    });
    let row = match count {
        Some(count) => {
            let parent = name.rfind('/').map_or(0, |slash| slash + 1);
            row.child(div().flex_none().size(px(8.)).rounded_full().bg(dot))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .when(parent > 0, |label| {
                            label.child(
                                div()
                                    .text_color(theme.colors.text_tertiary)
                                    .child(emphasized(&name[..parent], query, cx)),
                            )
                        })
                        .child(title(&name[parent..], query, cx)),
                )
                .child(hint(count.to_string(), cx))
        }
        None => row
            .child(
                div()
                    .flex()
                    .flex_none()
                    .w(px(8.))
                    .justify_center()
                    .text_color(theme.colors.text_secondary)
                    .child("+"),
            )
            .child(
                div()
                    .flex_none()
                    .text_color(theme.colors.text_secondary)
                    .child(t!("editor:tagSuggest.create")),
            )
            .child(
                div()
                    .min_w_0()
                    .mr_auto()
                    .px(px(5.))
                    .h(px(18.))
                    .line_height(px(16.))
                    .truncate()
                    .border_1()
                    .border_dashed()
                    .border_color(fade(dot, 45.))
                    .rounded(theme.radius.sm)
                    .text_color(tone.ink)
                    .text_size(theme.scale.text.xs2)
                    .font_weight(FontWeight::MEDIUM)
                    .child(name.to_owned()),
            )
            .child(hint(t!("editor:tagSuggest.new"), cx)),
    };
    row.when(active, |row| row.child(KeyHint::new(vec!["↩".into()])))
}

pub(super) fn child_row(item: &SlashItem, active: bool, cx: &App) -> AnyElement {
    slash_item(item, None, "", active, cx).into_any_element()
}

pub(super) fn choice_row(
    choice: &Choice,
    kind: TriggerKind,
    query: &str,
    active: bool,
    cx: &App,
) -> AnyElement {
    let matched = matched_text(kind, query);
    let row = match choice {
        Choice::Slash(SlashEntry::Group {
            title: name,
            tile: icon,
            ..
        }) => frame(active, cx)
            .child(tile(icon.clone(), active, cx))
            .child(title(name, "", cx))
            .child(
                Icon::new(IconName::ArrowRight01Icon)
                    .size(cx.theme().scale.icon.sm)
                    .color(cx.theme().colors.text_tertiary),
            ),
        Choice::Slash(SlashEntry::Item { item, .. }) => slash_item(item, None, matched, active, cx),
        Choice::Slash(SlashEntry::Found { item, group }) => {
            slash_item(item, group.as_ref(), matched, active, cx)
        }
        Choice::Note(note) => link(
            file_icon(&note.path),
            &note.title,
            parent_dir(&note.path),
            matched,
            active,
            cx,
        ),
        Choice::Heading(heading) => link(
            IconName::HeadingIcon,
            &heading.title,
            note_name(&heading.path),
            matched,
            active,
            cx,
        ),
        Choice::Create(name) => link(
            IconName::PlusSignIcon,
            &t!("editor:linkSuggest.create", name = name),
            "",
            "",
            active,
            cx,
        ),
        Choice::Tag { name, count } => tag(name, *count, matched, active, cx),
        Choice::Person { handle, count } => frame(active, cx)
            .pl(px(8.))
            .child(title(&format!("@{handle}"), "", cx))
            .child(match count {
                Some(count) => hint(t!("editor:people.notes", count = *count), cx),
                None => hint(t!("editor:people.create"), cx),
            }),
        Choice::Address(address) => link(
            file_icon(&address.path),
            &address.title,
            &address.insert,
            matched,
            active,
            cx,
        ),
        Choice::Snippet { label, detail, .. } => frame(active, cx)
            .pl(px(8.))
            .child(title(label, "", cx))
            .child(hint(detail.clone(), cx)),
    };
    row.into_any_element()
}

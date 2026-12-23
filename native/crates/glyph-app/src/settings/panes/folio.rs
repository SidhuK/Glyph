use glyph_core::settings::{
    FolioArea, FolioDetail, FolioVisibility, SettingsScope, app_settings::FOLIO_VISIBILITY,
    load::settings_load, setting_write,
};
use gpui::{AnyElement, App, IntoElement, SharedString, Window, div, prelude::*, px};

use crate::{
    settings::{
        pane::Pane,
        parts::{Label, Section, SettingsButton, SettingsRow, Tone},
    },
    t,
    theme::ActiveTheme as _,
};

fn text(key: &str) -> SharedString {
    t!(&format!("settings.folio:{key}"))
}

fn heading(pane: &Pane, cx: &App) -> impl IntoElement + use<> {
    let shown = pane.clone();
    let reset = SettingsButton::new("reset-folio", text("reset"), move |_, cx| {
        shown.save(cx, |core, _| {
            setting_write(core, &FOLIO_VISIBILITY, &FolioVisibility::default())
        });
    })
    .tone(Tone::Text)
    .hint(text("showEverything"));
    let theme = cx.theme();
    div()
        .flex()
        .flex_none()
        .items_start()
        .justify_between()
        .gap(px(12.))
        .px(px(4.))
        .child(
            div()
                .min_w_0()
                .text_size(theme.scale.text.xs)
                .line_height(theme.scale.leading(theme.scale.text.xs, 1.45))
                .text_color(theme.colors.text_secondary)
                .child(text("description")),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .h(theme.scale.text.base * 1.35)
                .items_center()
                .child(reset),
        )
}

fn detail_row(
    pane: &Pane,
    area: FolioArea,
    detail: FolioDetail,
    section: &str,
    cx: &App,
) -> SettingsRow {
    let ui = &pane.settings(cx).ui;
    let is_blocked = detail == FolioDetail::TaskProgress && !ui.show_task_progress_rings;
    let help = match detail {
        _ if is_blocked => Some(text("taskProgressOff")),
        FolioDetail::FilterField => Some(text("filterFieldHint")),
        _ => None,
    };
    let item = text(&format!("items.{detail}"));
    let spoken = t!(
        "settings.folio:itemAria",
        section = section,
        item = item.clone()
    );
    let id = SharedString::from(format!("folio-{area}-{detail}"));
    let is_on = ui.folio_visibility.shows(area, detail);
    let shown = pane.clone();
    let row = SettingsRow::new(id, Label::new(item))
        .spoken(spoken)
        .toggle(is_on, move |is_shown, _, cx| {
            shown.save(cx, move |core, _| {
                let stored = settings_load(core, &SettingsScope::Global);
                let mut visibility = stored.ui.folio_visibility;
                visibility.set(area, detail, is_shown);
                setting_write(core, &FOLIO_VISIBILITY, &visibility)
            });
        })
        .toggle_disabled(is_blocked);
    match help {
        Some(help) => row.help(help),
        None => row,
    }
}

fn section(pane: &Pane, id: &'static str, area: FolioArea, key: &str, cx: &App) -> Section {
    let title = text(&format!("{key}.title"));
    let rows = area
        .details()
        .iter()
        .map(|detail| detail_row(pane, area, *detail, &title, cx));
    let rows: Vec<_> = rows.collect();
    let section = pane
        .section(id, title, cx)
        .description(text(&format!("{key}.description")));
    let section = match area {
        FolioArea::List => section.row(
            pane.choice("appearance-layout-folio-sort", text("sort.label"), cx)
                .help(text("sort.description")),
        ),
        FolioArea::Page | FolioArea::Card => section,
    };
    section.rows(rows)
}

pub(super) fn content(pane: &Pane, _: &mut Window, cx: &mut App) -> Vec<AnyElement> {
    let sections = [
        ("folio-notes-list", FolioArea::List, "list"),
        ("folio-all-notes-page", FolioArea::Page, "page"),
        ("folio-note-cards", FolioArea::Card, "cards"),
    ];
    let sections = sections.map(|(id, area, key)| section(pane, id, area, key, cx));
    std::iter::once(heading(pane, cx).into_any_element())
        .chain(sections.map(IntoElement::into_any_element))
        .collect()
}

use chrono::NaiveDate;
use glyph_core::{api::TaskRecord, dates::parse_iso_date, tasks::title::note_path_label};
use gpui::{App, Div, Hsla, IntoElement, SharedString, div, prelude::*, px, relative};

use super::{due_label, due_tone, full_date};
use crate::{
    assets::IconName,
    t,
    theme::ActiveTheme as _,
    ui::{Hinted as _, Icon, tabular},
};

const NOTE_SHARE: f32 = 0.32;

fn chip(icon: Option<IconName>, ink: Hsla, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(4.))
        .text_size(theme.scale.text.xs)
        .line_height(theme.scale.leading(theme.scale.text.xs, 1.5))
        .text_color(ink)
        .font_features(tabular())
        .whitespace_nowrap()
        .children(icon.map(|icon| Icon::new(icon).size(theme.scale.icon.xs).color(ink)))
}

pub fn date_chip(due: &str, today: NaiveDate, cx: &App) -> impl IntoElement + use<> {
    let ink = due_tone(due, today, cx.theme());
    let hint = parse_iso_date(due).map(|date| SharedString::from(full_date(date, cx)));
    chip(Some(IconName::Calendar03Icon), ink, cx)
        .id("due")
        .child(due_label(due, today, cx))
        .when_some(hint, |chip, hint| chip.hinted(hint))
}

pub fn invalid_date_chip(cx: &App) -> impl IntoElement + use<> {
    let ink = cx.theme().colors.text_error;
    chip(Some(IconName::Alert02Icon), ink, cx)
        .id("invalid-date")
        .child(t!("tasks.invalidDate"))
        .hinted(t!("tasks.invalidDateHint"))
}

pub fn note_chip(record: &TaskRecord, is_wide: bool, cx: &App) -> impl IntoElement + use<> {
    let ink = cx.theme().colors.text_tertiary;
    let width = match is_wide {
        true => 1.,
        false => NOTE_SHARE,
    };
    let name = SharedString::from(record.display_note_title().to_owned());
    chip(Some(IconName::File01Icon), ink, cx)
        .id("note")
        .min_w_0()
        .max_w(relative(width))
        .child(div().min_w_0().truncate().child(name))
        .hinted(SharedString::from(
            note_path_label(&record.note_path).to_owned(),
        ))
}

pub fn subtask_chip(record: &TaskRecord, cx: &App) -> Option<impl IntoElement + use<>> {
    let theme = cx.theme();
    (record.subtask_total > 0).then(|| {
        let progress = t!(
            "tasks.subtaskProgress",
            done = record.subtask_done,
            total = record.subtask_total
        );
        chip(None, theme.colors.text_tertiary, cx)
            .id("subtasks")
            .px(px(5.))
            .rounded(theme.radius.sm)
            .bg(theme.colors.bg_hover)
            .child(format!("{}/{}", record.subtask_done, record.subtask_total))
            .hinted(progress)
    })
}

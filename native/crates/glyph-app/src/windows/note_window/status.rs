use gpui::{
    App, Context, FontWeight, Hsla, IntoElement, SharedString, div, prelude::*, px, relative,
};

use super::NoteWindow;
use crate::{
    assets::IconName,
    editor::SaveState,
    t,
    theme::{
        ActiveTheme as _,
        color::{fade, mix},
    },
    ui::{Icon, Pressable, tabular},
};

const HEIGHT: f32 = 28.;

fn failure(note: &NoteWindow, state: &SaveState) -> Option<String> {
    let error = match state {
        SaveState::Failed(error) | SaveState::Unreadable(error) => error.clone(),
        SaveState::Conflict => t!("editor:conflict.pending").to_string(),
        _ => return None,
    };
    (note.dismissed.as_ref() != Some(&error)).then_some(error)
}

fn progress(note: &NoteWindow, state: &SaveState, cx: &App) -> Option<(SharedString, Hsla)> {
    let colors = cx.theme().colors;
    let muted = colors.text_tertiary;
    match state {
        SaveState::Loading => Some((t!("windows.status.opening"), colors.text_secondary)),
        SaveState::Saving => Some((t!("windows.status.saving"), colors.text_secondary)),
        SaveState::Unsaved => Some((
            t!("windows.status.edited"),
            mix(colors.status_warning_fg, 84., muted),
        )),
        SaveState::Saved if note.shows_saved => Some((
            t!("windows.status.saved"),
            mix(colors.status_success_fg, 78., muted),
        )),
        _ => None,
    }
}

pub(super) fn status_bar(
    note: &NoteWindow,
    cx: &mut Context<NoteWindow>,
) -> impl IntoElement + use<> {
    let state = note.state(cx);
    let window = cx.entity();
    let theme = cx.theme();
    let colors = theme.colors;
    let danger = colors.status_danger_fg;
    let bar = div()
        .id("note-window-status")
        .flex()
        .flex_none()
        .h(px(HEIGHT))
        .items_center()
        .justify_between()
        .gap(px(12.))
        .px(px(16.))
        .border_t_1()
        .text_size(theme.scale.text.xs2)
        .line_height(relative(1.));
    if let Some(error) = failure(note, &state) {
        let shown = error.clone();
        return bar
            .border_color(fade(danger, 32.))
            .bg(fade(colors.status_danger_bg, 88.))
            .text_color(danger)
            .child(
                div()
                    .debug_selector(|| "note-window-error".into())
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .line_height(relative(1.4))
                    .font_weight(FontWeight::MEDIUM)
                    .child(error),
            )
            .child(
                Pressable::new("dismiss-error")
                    .size(px(20.))
                    .justify_center()
                    .rounded(theme.radius.sm)
                    .hover_fill(fade(danger, 12.))
                    .child(Icon::new(IconName::Cancel01Icon).size(theme.scale.icon.xs))
                    .on_click(move |_, _, cx| {
                        let shown = shown.clone();
                        window.update(cx, |note, cx| {
                            note.dismissed = Some(shown);
                            cx.notify();
                        });
                    }),
            );
    }
    let words = t!("quickNoteWindow.words", count = note.words as i64);
    bar.border_color(fade(colors.border_default, 36.))
        .text_color(colors.text_tertiary)
        .child(
            div()
                .min_w_0()
                .truncate()
                .line_height(relative(1.4))
                .font_features(tabular())
                .child(words),
        )
        .children(progress(note, &state, cx).map(|(label, ink)| {
            div()
                .flex_none()
                .text_color(ink)
                .font_weight(FontWeight::MEDIUM)
                .child(label)
        }))
}

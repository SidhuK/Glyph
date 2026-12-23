use gpui::{
    AnyElement, Context, Entity, FontWeight, IntoElement, KeyDownEvent, Pixels, SharedString,
    Subscription, Window, div, prelude::*, px, relative,
};
use gpui_component::input::InputState;

use crate::{
    editor::{
        NoteEditor,
        vim::{Prompt, VimState},
    },
    t,
    theme::ActiveTheme as _,
    ui::bare_input,
};

const FIELD_HEIGHT: Pixels = px(20.);

pub(super) struct Asking {
    pub prompt: Prompt,
    pub input: Entity<InputState>,
    pub _events: Subscription,
}

#[derive(Default)]
pub struct VimBar {
    pub state: VimState,
    pub(super) asking: Option<Asking>,
    pub(super) refusal: Option<SharedString>,
    pub(super) listing: Option<SharedString>,
}

impl Prompt {
    fn sign(self) -> &'static str {
        match self {
            Self::Command => ":",
            Self::Search => "/",
            Self::SearchBack => "?",
        }
    }
}

impl NoteEditor {
    pub(in crate::editor) fn vim_bar(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.mode.is_raw() || !self.settings.vim {
            return None;
        }
        let theme = cx.theme().clone();
        let colors = theme.colors;
        let metrics = self.metrics(&theme, window);
        let row = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .w_full()
            .when_some(metrics.column, |row, column| {
                row.max_w(column + metrics.gutter * 2.)
            })
            .pt(px(7.))
            .pb(px(8.))
            .px(metrics.gutter)
            .font_family(theme.fonts.mono.clone())
            .text_size(theme.scale.text.xs2)
            .font_weight(FontWeight::MEDIUM)
            .line_height(relative(1.3))
            .text_color(colors.text_tertiary);
        let row = match (&self.vim.asking, &self.vim.refusal, self.vim.state.asks()) {
            (Some(asking), ..) => row
                .capture_key_down(cx.listener(|note, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        note.vim_dismiss(window, cx);
                    }
                }))
                .child(asking.prompt.sign())
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .h(FIELD_HEIGHT)
                        .my((theme.scale.text.xs2 * 1.3 - FIELD_HEIGHT) / 2.)
                        .text_color(colors.text_primary)
                        .child(bare_input(&asking.input).text_size(theme.scale.text.xs2)),
                ),
            (None, _, Some(text)) => row.child(t!("editor:vim.confirm", text = text)),
            (None, Some(refusal), None) => row.child(
                div()
                    .text_color(colors.status_danger_fg)
                    .child(refusal.clone()),
            ),
            (None, None, None) if self.vim.listing.is_some() => {
                row.children(self.vim.listing.clone())
            }
            (None, None, None) => {
                let state = &self.vim.state;
                let recording = state.recording().map(|name| format!("@{name}"));
                row.child(format!("--{}--", state.mode().label()))
                    .children(recording)
            }
        };
        Some(
            div()
                .flex()
                .flex_none()
                .justify_center()
                .w_full()
                .border_t_1()
                .border_color(colors.border_light)
                .bg(colors.bg_primary)
                .child(row)
                .into_any_element(),
        )
    }
}

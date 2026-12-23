use std::time::Duration;

use glyph_core::api::{ai_secret_clear, ai_secret_set};
use gpui::{AppContext as _, Context, FontWeight, IntoElement, Window, div, prelude::*, px};

use super::{AiPane, text};
use crate::{
    settings::parts::{Section, SettingsButton, success_notice, text_box},
    theme::ActiveTheme as _,
};

const SAVED_NOTICE: Duration = Duration::from_secs(3);

impl AiPane {
    pub(super) fn save_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = self.key.read(cx).value().to_string();
        if !key.trim().is_empty() {
            self.change_key(Some(key), window, cx);
        }
    }

    pub(super) fn change_key(
        &mut self,
        key: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(profile) = self.draft.as_ref().map(|draft| draft.id.clone()) else {
            return;
        };
        self.pane.rows.update(cx, |rows, cx| rows.clear_error(cx));
        let has_key = key.is_some();
        let (id, saved) = (profile.clone(), self.pane.clone());
        let written = self.pane.in_background(cx, move |core, window| match key {
            Some(key) => ai_secret_set(core, window, id, key),
            None => ai_secret_clear(core, window, id),
        });
        self.changing_key = Some(cx.spawn_in(window, async move |ai, cx| {
            let written = written.await;
            let shown = ai.update_in(cx, |ai, window, cx| {
                if let Err(error) = written {
                    saved.rows.update(cx, |rows, cx| rows.fail(error, cx));
                    return;
                }
                if ai.draft.as_ref().is_none_or(|draft| draft.id != profile) {
                    return;
                }
                ai.has_key = Some(has_key);
                ai.forget_models();
                ai.key.update(cx, |key, cx| key.set_value("", window, cx));
                ai.key_notice = has_key.then(|| ai.show_key_notice(cx));
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "settings closed while a key was saved");
            }
        }));
    }

    fn show_key_notice(&self, cx: &mut Context<Self>) -> gpui::Task<()> {
        cx.spawn(async move |ai, cx| {
            cx.background_executor().timer(SAVED_NOTICE).await;
            let hidden = ai.update(cx, |ai, cx| {
                ai.key_notice = None;
                cx.notify();
            });
            if let Err(error) = hidden {
                tracing::debug!(%error, "settings closed before the notice was hidden");
            }
        })
    }

    fn key_status(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        let (label, dot) = match self.has_key {
            Some(true) => ("apiKey.active", colors.color_green_500),
            Some(false) => ("apiKey.missing", colors.color_red_500),
            None => ("apiKey.unknown", colors.color_yellow_500),
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .text_size(theme.scale.text.sm)
            .font_weight(FontWeight::MEDIUM)
            .text_color(colors.text_secondary)
            .child(div().size(px(6.)).rounded_full().bg(dot))
            .child(text(label))
    }

    pub(super) fn api_key(&self, window: &Window, cx: &Context<Self>) -> Section {
        let (saver, clearer) = (cx.entity(), cx.entity());
        let save = SettingsButton::new("save-key", text("apiKey.save"), move |window, cx| {
            saver.update(cx, |ai, cx| ai.save_key(window, cx));
        });
        let clear = (self.has_key == Some(true)).then(|| {
            SettingsButton::new("clear-key", text("apiKey.clear"), move |window, cx| {
                clearer.update(cx, |ai, cx| ai.change_key(None, window, cx));
            })
        });
        let label = match self.has_key {
            Some(true) => text("apiKey.update"),
            _ => text("apiKey.set"),
        };
        let field = div()
            .flex()
            .flex_col()
            .w(px(240.))
            .gap(px(8.))
            .child(text_box(&self.key, gpui::relative(1.), false, window, cx))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(save)
                    .children(clear),
            )
            .children(
                self.key_notice
                    .is_some()
                    .then(|| success_notice(text("apiKey.saved"), cx)),
            );
        Section::new(text("apiKey.title"))
            .description(text("apiKey.description"))
            .aside(self.key_status(cx))
            .row(
                self.pane
                    .row("ai-api-key", label, cx)
                    .help(text("apiKey.help"))
                    .control(field),
            )
    }
}

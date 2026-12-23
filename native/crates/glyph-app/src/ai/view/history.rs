use glyph_core::api::AiChatHistorySummary;
use gpui::{Context, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px, relative};

use super::AssistantView;
use crate::{
    ai::provider_logo,
    t,
    theme::ActiveTheme as _,
    ui::{FocusRing as _, Glyph, HoverFill, HoverFilled as _, Named as _},
};

const LIST_HEIGHT: f32 = 160.;
const ROW_HEIGHT: f32 = 32.;
const SMALLEST_ROW: f32 = 30.;
const OPENING_OPACITY: f32 = 0.6;

impl AssistantView {
    pub(super) fn history(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme().clone();
        let colors = theme.colors;
        let chats = self.assistant.read(cx).history().chats.clone();
        let is_empty = chats.as_ref().is_some_and(Vec::is_empty);
        let rows: Vec<_> = chats
            .unwrap_or_default()
            .into_iter()
            .map(|chat| self.chat_row(chat, cx).into_any_element())
            .collect();
        let empty = is_empty.then(|| {
            div()
                .p(px(8.))
                .text_center()
                .text_size(theme.scale.text.xs)
                .text_color(colors.text_tertiary)
                .child(t!("ai.panel.noHistory"))
        });
        self.column(window)
            .debug_selector(|| "assistant-history".into())
            .flex_none()
            .pt(px(8.))
            .child(
                div()
                    .px(px(8.))
                    .mb(px(4.))
                    .text_size(theme.scale.text.xs)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text_secondary)
                    .child(t!("ai.panel.recentChats")),
            )
            .child(
                div()
                    .id("assistant-chats")
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .max_h(px(LIST_HEIGHT))
                    .overflow_y_scroll()
                    .children(rows)
                    .children(empty),
            )
    }

    fn chat_row(
        &self,
        chat: AiChatHistorySummary,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        let history = self.assistant.read(cx).history();
        let is_selected = history.selected.as_ref() == Some(&chat.job_id);
        let is_opening = history.opening.as_ref() == Some(&chat.job_id);
        let title = if chat.title.is_empty() {
            t!("ai.panel.untitledChat")
        } else {
            SharedString::from(chat.title)
        };
        let logo = chat
            .provider
            .map(|provider| Glyph::from(provider_logo(provider, cx)).size(theme.scale.icon.md));
        let id = chat.job_id;
        div()
            .id(SharedString::from(format!("chat-{id}")))
            .named_button(title.clone())
            .aria_selected(is_selected)
            .debug_selector({
                let title = title.clone();
                move || format!("chat-{title}")
            })
            .flex()
            .items_center()
            .gap(px(8.))
            .h(theme.scale.px(ROW_HEIGHT))
            .min_h(px(SMALLEST_ROW))
            .px(px(8.))
            .rounded(theme.radius.md)
            .text_size(theme.scale.text.sm)
            .line_height(relative(1.4))
            .text_color(colors.text_primary)
            .cursor_pointer()
            .tab_index(0)
            .inner_focus_ring(cx)
            .map(|row| match is_selected {
                true => row.bg(colors.bg_active),
                false => row.hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md)),
            })
            .child(div().flex_1().min_w_0().truncate().child(title))
            .children(logo)
            .map(|row| match is_opening {
                true => row.opacity(OPENING_OPACITY),
                false => row.on_click(cx.listener(move |view, _, _, cx| {
                    let id = id.clone();
                    view.assistant
                        .update(cx, |assistant, cx| assistant.open_chat(id, cx));
                })),
            })
    }
}

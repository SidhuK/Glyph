use glyph_core::api::{AiMessage, AiMessageContextItem};
use gpui::{App, IntoElement, SharedString, div, prelude::*, px, relative};

use super::AssistantView;
use crate::{assets::IconName, theme::ActiveTheme as _, ui::Icon};

fn context_pill(item: &AiMessageContextItem, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let icon = match item.kind.as_str() {
        "file" | "selection" => IconName::File,
        _ => IconName::Archive04Icon,
    };
    div()
        .flex()
        .items_center()
        .gap(px(3.))
        .max_w_full()
        .py(px(2.))
        .px(px(6.))
        .rounded(theme.radius.sm)
        .bg(theme.colors.bg_hover)
        .text_size(theme.scale.text.xs)
        .line_height(relative(1.4))
        .text_color(theme.colors.text_secondary)
        .child(Icon::new(icon).size(theme.scale.icon.xs))
        .child(div().min_w_0().truncate().child(item.label.clone()))
}

pub(super) fn user_message(message: &AiMessage, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let pills = message.context.as_deref().unwrap_or_default();
    let pills: Vec<_> = pills.iter().map(|item| context_pill(item, cx)).collect();
    let text = SharedString::from(message.content.trim().to_owned());
    div().flex().justify_end().child(
        div()
            .max_w(relative(0.88))
            .min_w_0()
            .py(px(8.))
            .px(px(12.))
            .rounded(theme.radius.lg)
            .bg(theme.colors.bg_active)
            .when(!pills.is_empty(), |bubble| {
                bubble.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(4.))
                        .mb(px(5.))
                        .children(pills),
                )
            })
            .child(AssistantView::chat_text(text, cx)),
    )
}

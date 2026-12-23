use std::time::Duration;

use glyph_core::ai_chat::{Activity, ActivityKind};
use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement, SharedString, Window, div, point,
    prelude::*, px, relative,
};

use super::{
    ACTION_GAP, ACTION_ICON, ACTION_SIZE, AssistantView, bubble::user_message, markdown::ReplyKey,
    state::message_state,
};
use crate::{
    ai::orb::{Orb, OrbState},
    app::settings,
    assets::IconName,
    t,
    theme::{ActiveTheme as _, color::fade, motion::Curve},
    ui::{HoverFill, HoverFilled as _, Icon, IconButton, drift, presence},
};

const THINKING_IN: Duration = Duration::from_millis(180);
const THINKING_RISE: f32 = 4.;
const RETRY_HEIGHT: f32 = 32.;
const REPLY_ACTION_HEIGHT: f32 = 26.;

pub(super) fn activity_text(activity: Activity) -> SharedString {
    match (activity.kind, activity.is_slow) {
        (ActivityKind::Thinking, false) => t!("ai.thread.thinking"),
        (ActivityKind::Thinking, true) => t!("ai.thread.stillThinking"),
        (ActivityKind::Working, false) => t!("ai.thread.working"),
        (ActivityKind::Working, true) => t!("ai.thread.stillWorking"),
        (ActivityKind::Writing, _) => t!("ai.thread.writing"),
    }
}

const fn orb_state(kind: ActivityKind) -> OrbState {
    match kind {
        ActivityKind::Thinking => OrbState::Solving,
        ActivityKind::Working => OrbState::Working,
        ActivityKind::Writing => OrbState::Composing,
    }
}

pub(super) fn activity_row(
    activity: Activity,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let motion = (THINKING_IN, Curve::EaseOut);
    let shown = presence("assistant-activity", true, motion, motion, window, cx);
    let theme = cx.theme();
    let row = div()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(theme.scale.text.xs)
        .text_color(theme.colors.text_secondary)
        .child(Orb(orb_state(activity.kind)))
        .child(activity_text(activity));
    drift(row, shown, point(px(0.), px(THINKING_RISE * (1. - shown))))
}

impl AssistantView {
    pub(super) fn message(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let assistant = self.assistant.read(cx);
        let conversation = assistant.conversation();
        let message = conversation.messages().get(index)?.clone();
        if message.role == "user" {
            return Some(user_message(&message, cx).into_any_element());
        }
        let mode = settings(cx).ui.ai_assistant_mode;
        let state = message_state(conversation, index, mode);
        let activity = assistant.activity();
        let text = message.content.trim().to_owned();
        let has_text = !text.is_empty();
        let body = match activity.filter(|_| state.is_pending) {
            Some(activity) => Some(activity_row(activity, window, cx).into_any_element()),
            None if !has_text || state.is_in_timeline => None,
            None if state.is_streaming => Some(Self::growing_text(
                ReplyKey::Message(index),
                &text,
                true,
                cx,
            )),
            None => Some(self.markdown(ReplyKey::Message(index), &text, window, cx)),
        };
        let failed = state
            .is_failed
            .then(|| self.failed_reply(index, cx).into_any_element());
        let actions = has_text.then(|| self.reply_actions(index, text, cx).into_any_element());
        let citations = (state.is_last && state.shows_timeline && has_text)
            .then(|| self.citations(cx))
            .flatten();
        let timeline = state
            .shows_timeline
            .then(|| self.timeline(state, window, cx))
            .flatten();
        let parts: Vec<_> = [body, failed, actions, citations]
            .into_iter()
            .flatten()
            .collect();
        if parts.is_empty() && timeline.is_none() {
            return None;
        }
        let reply = (!parts.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .gap(px(4.))
                .children(parts)
        });
        Some(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .gap(px(8.))
                .children(reply)
                .children(timeline)
                .into_any_element(),
        )
    }

    fn failed_reply(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        let retry = div()
            .id(("retry-failed", index))
            .debug_selector(|| "retry-failed".into())
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .h(theme.scale.px(RETRY_HEIGHT))
            .px(px(10.))
            .rounded_full()
            .border_1()
            .border_color(colors.status_danger_border)
            .text_color(colors.status_danger_fg)
            .text_size(theme.scale.text.xs)
            .line_height(relative(1.3))
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .hover_fill(HoverFill::new(colors.status_danger_bg, px(999.)))
            .child(Icon::new(IconName::ArrowReloadHorizontalIcon).size(theme.scale.icon.xs))
            .child(t!("ai.thread.retry"))
            .on_click(cx.listener(move |view, _, _, cx| view.retry(index, cx)));
        inline_error(t!("ai.thread.responseFailed"), cx)
            .mt(px(4.))
            .child(retry)
    }

    fn reply_actions(
        &self,
        index: usize,
        text: String,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let scale = &cx.theme().scale;
        let (width, icon_size) = (scale.px(ACTION_SIZE), scale.px(ACTION_ICON));
        let button = |id: &'static str, icon: IconName, label: SharedString| {
            IconButton::new((id, index), icon)
                .size(px(REPLY_ACTION_HEIGHT))
                .width(width)
                .icon_size(icon_size)
                .hint(label)
        };
        let saved = text.clone();
        let can_ask = self.assistant.read(cx).can_ask();
        div()
            .flex()
            .items_center()
            .mt(px(4.))
            .ml(px(-8.))
            .gap(px(ACTION_GAP))
            .child(
                button(
                    "copy-reply",
                    IconName::Copy01Icon,
                    t!("ai.thread.copyResponse"),
                )
                .on_click(cx.listener(move |view, _, _, cx| view.copy(&text, cx))),
            )
            .child(
                button("save-reply", IconName::Save, t!("ai.thread.saveResponse"))
                    .on_click(cx.listener(move |view, _, _, cx| view.save(saved.clone(), cx))),
            )
            .child(
                button(
                    "retry-reply",
                    IconName::ArrowReloadHorizontalIcon,
                    t!("ai.thread.retryResponse"),
                )
                .disabled(!can_ask)
                .on_click(cx.listener(move |view, _, _, cx| view.retry(index, cx))),
            )
    }
}

pub(super) fn inline_error(text: SharedString, cx: &App) -> gpui::Div {
    let theme = cx.theme();
    let colors = theme.colors;
    div()
        .flex()
        .self_start()
        .max_w_full()
        .items_center()
        .gap(px(8.))
        .py(px(10.))
        .px(px(14.))
        .rounded(theme.radius.md)
        .border_1()
        .border_color(colors.status_danger_border)
        .bg(fade(colors.status_danger_bg, 60.))
        .text_color(colors.status_danger_fg)
        .text_size(theme.scale.text.sm)
        .line_height(relative(1.4))
        .font_weight(FontWeight::MEDIUM)
        .child(
            div()
                .flex_none()
                .size(px(6.))
                .rounded_full()
                .bg(colors.status_danger_fg),
        )
        .child(div().min_w_0().child(text))
}

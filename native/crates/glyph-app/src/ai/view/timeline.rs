use glyph_core::ai_chat::TimelineEntry;
use gpui::{AnyElement, Context, IntoElement, Window, div, prelude::*, px};

use super::{
    AssistantView,
    markdown::ReplyKey,
    message::{activity_row, inline_error},
    state::MessageState,
};
use crate::t;

impl AssistantView {
    pub(super) fn timeline(
        &mut self,
        state: MessageState,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let assistant = self.assistant.read(cx);
        let activity = assistant.activity().filter(|_| state.is_in_timeline);
        let entries: Vec<_> = assistant
            .conversation()
            .timeline()
            .entries()
            .iter()
            .cloned()
            .enumerate()
            .collect();
        let is_growing = activity.is_some();
        let rows: Vec<_> = entries
            .into_iter()
            .filter_map(|(index, entry)| match entry {
                TimelineEntry::Citation { .. } => None,
                TimelineEntry::Text { text, .. } if text.trim().is_empty() => None,
                TimelineEntry::Text { text, .. } if is_growing => Some(Self::growing_text(
                    ReplyKey::Entry(index),
                    text.trim(),
                    false,
                    cx,
                )),
                TimelineEntry::Text { text, .. } => {
                    Some(self.markdown(ReplyKey::Entry(index), text.trim(), window, cx))
                }
                TimelineEntry::ToolFailed { tool, .. } => {
                    Some(inline_error(t!("ai.toolFailed", tool = tool), cx).into_any_element())
                }
            })
            .collect();
        let status = activity.map(|activity| activity_row(activity, cx).into_any_element());
        if rows.is_empty() && status.is_none() {
            return None;
        }
        Some(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .gap(px(8.))
                .children(rows)
                .children(status)
                .into_any_element(),
        )
    }
}

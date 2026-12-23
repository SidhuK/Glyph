use glyph_core::{
    ai_chat::{ChatStatus, Conversation, TimelineEntry},
    api::AiAssistantMode,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct MessageState {
    pub is_pending: bool,
    pub is_failed: bool,
    pub is_streaming: bool,
    pub is_last: bool,
    pub shows_timeline: bool,
    pub is_in_timeline: bool,
}

pub(super) fn message_state(
    conversation: &Conversation,
    index: usize,
    mode: AiAssistantMode,
) -> MessageState {
    let messages = conversation.messages();
    let Some(message) = messages.get(index).filter(|one| one.role != "user") else {
        return MessageState::default();
    };
    let has_text = !message.content.trim().is_empty();
    let is_last = index + 1 == messages.len();
    let is_last_reply = messages[index + 1..]
        .iter()
        .all(|later| later.role == "user");
    let timeline = conversation.timeline().entries();
    let has_text_entry = timeline
        .iter()
        .any(|entry| matches!(entry, TimelineEntry::Text { .. }));
    let is_streaming = matches!(conversation.status(), ChatStatus::Streaming);
    let shows_timeline = is_last_reply && mode != AiAssistantMode::Chat;
    MessageState {
        is_pending: is_last && !has_text && conversation.is_awaiting_reply(),
        is_failed: is_last && matches!(conversation.status(), ChatStatus::Failed(_)),
        is_streaming: is_streaming && is_last_reply && has_text,
        is_last,
        shows_timeline,
        is_in_timeline: shows_timeline && has_text_entry,
    }
}

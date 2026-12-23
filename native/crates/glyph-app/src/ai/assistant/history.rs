use glyph_core::api::{AiChatHistorySummary, ai_chat_history_get, ai_chat_history_list};
use gpui::{Context, SharedString};

use super::{Assistant, AssistantEvent};

const SHOWN_CHATS: u32 = 14;

#[derive(Default)]
pub struct ChatList {
    pub chats: Option<Vec<AiChatHistorySummary>>,
    pub selected: Option<String>,
    pub opening: Option<String>,
    pub error: Option<SharedString>,
}

impl Assistant {
    pub fn history(&self) -> &ChatList {
        &self.history
    }

    pub fn read_history(&mut self, cx: &mut Context<Self>) {
        let read = self.access.run(cx, |core, window| {
            ai_chat_history_list(core, window, Some(SHOWN_CHATS))
        });
        self.finish(read, cx, |assistant, chats, _| match chats {
            Ok(chats) => {
                assistant.history.chats = Some(chats);
                assistant.history.error = None;
            }
            Err(error) => assistant.history.error = Some(error.into()),
        });
    }

    pub fn open_chat(&mut self, id: String, cx: &mut Context<Self>) {
        self.stop(cx);
        self.history.opening = Some(id.clone());
        self.history.error = None;
        let wanted = id.clone();
        let read = self.access.run(cx, move |core, window| {
            ai_chat_history_get(core, window, wanted)
        });
        self.finish(read, cx, move |assistant, detail, cx| {
            if assistant.history.opening.as_ref() != Some(&id) {
                return;
            }
            assistant.history.opening = None;
            match detail {
                Ok(detail) => {
                    if let Some(job) = assistant.conversation.restore(&id, detail) {
                        assistant.cancel(job, cx);
                    }
                    assistant.history.selected = Some(id);
                    cx.emit(AssistantEvent::Opened);
                }
                Err(error) => assistant.history.error = Some(error.into()),
            }
        });
        cx.notify();
    }
}

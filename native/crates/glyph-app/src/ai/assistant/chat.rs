use std::time::Duration;

use glyph_core::{
    ai_chat::{
        AttachedContext, ChatPrompt, ChatSend, PromptContext, SLOW_REPLY_MS, SelectedPassage,
        build_prompt_context,
    },
    api::{ai_chat_cancel, ai_chat_start},
};
use gpui::{AppContext as _, Context, EntityId, SharedString};
use gpui_component::input::InputContent;

use super::{Assistant, AssistantEvent, Preparing, now_ms};
use crate::app::settings;

pub struct Question {
    pub asker: EntityId,
    pub draft: InputContent,
    pub text: String,
    pub attached: AttachedContext,
    pub selection: Option<SelectedPassage>,
}

impl Assistant {
    pub fn can_ask(&self) -> bool {
        !self.is_awaiting_reply() && self.active.is_some()
    }

    pub fn ask(&mut self, question: Question, cx: &mut Context<Self>) {
        let Some(profile) = self.active.clone().filter(|_| self.can_ask()) else {
            return;
        };
        let Question {
            asker,
            draft,
            text,
            attached,
            selection,
        } = question;
        let unsent = draft.clone();
        self.conversation.dismiss_error();
        let built = self.access.run(cx, move |core, window| {
            build_prompt_context(core, window, &attached, selection.as_ref())
        });
        let task = cx.spawn(async move |assistant, cx| {
            let built = built.await;
            let sent = assistant.update(cx, |assistant, cx| {
                assistant.preparing = None;
                match built {
                    Ok(built) => assistant.send(text, profile.id, built, cx),
                    Err(error) => cx.emit(AssistantEvent::Unsent {
                        asker,
                        draft: unsent,
                        error: Some(error.into()),
                    }),
                }
                cx.notify();
            });
            if let Err(error) = sent {
                tracing::debug!(%error, "the space closed before the question was sent");
            }
        });
        self.preparing = Some(Preparing {
            asker,
            draft,
            _task: task,
        });
        cx.notify();
    }

    fn send(
        &mut self,
        text: String,
        profile_id: String,
        built: PromptContext,
        cx: &mut Context<Self>,
    ) {
        let prompt = ChatPrompt {
            text,
            profile_id,
            mode: settings(cx).ui.ai_assistant_mode,
            attachments: built.items,
            context: Some(built.payload),
            context_manifest: Some(built.manifest),
        };
        match self.conversation.send(prompt, now_ms()) {
            Ok(send) => self.start(send, cx),
            Err(error) => tracing::error!(?error, "the question could not be sent"),
        }
    }

    fn start(&mut self, send: ChatSend, cx: &mut Context<Self>) {
        let ChatSend { id, request } = send;
        let started = self
            .access
            .run(cx, move |core, window| ai_chat_start(core, window, request));
        self.finish(started, cx, move |assistant, started, cx| match started {
            Ok(started) => {
                if !assistant.conversation.started(id, &started.job_id) {
                    assistant.cancel(started.job_id, cx);
                }
            }
            Err(error) => assistant.conversation.failed_to_start(id, error),
        });
        self._clock = Some(cx.spawn(async move |assistant, cx| {
            let wait = Duration::from_millis(SLOW_REPLY_MS);
            cx.background_executor().timer(wait).await;
            if let Err(error) = assistant.update(cx, |_, cx| cx.notify()) {
                tracing::debug!(%error, "the space closed while a reply was awaited");
            }
        }));
    }

    pub(super) fn cancel(&self, job: String, cx: &mut Context<Self>) {
        let cancelled = self
            .access
            .run(cx, move |core, _| ai_chat_cancel(core, job));
        cx.background_spawn(async move {
            if let Err(error) = cancelled.await {
                tracing::error!(%error, "a chat could not be stopped");
            }
        })
        .detach();
    }

    pub fn stop(&mut self, cx: &mut Context<Self>) {
        if let Some(Preparing { asker, draft, .. }) = self.preparing.take() {
            cx.emit(AssistantEvent::Unsent {
                asker,
                draft,
                error: None,
            });
        }
        if let Some(job) = self.conversation.stop() {
            self.cancel(job, cx);
        }
        cx.notify();
    }

    pub fn start_over(&mut self, cx: &mut Context<Self>) {
        self.preparing = None;
        if let Some(job) = self.conversation.clear() {
            self.cancel(job, cx);
        }
        self.history.selected = None;
        cx.emit(AssistantEvent::Opened);
        cx.notify();
    }

    pub fn dismiss_error(&mut self, cx: &mut Context<Self>) {
        self.conversation.dismiss_error();
        cx.notify();
    }

    pub fn take_prompt(&mut self, reply: usize) -> Result<String, SharedString> {
        self.conversation
            .take_prompt_for_retry(reply)
            .filter(|prompt| !prompt.is_empty())
            .ok_or_else(|| crate::t!("ai.panel.retryWithoutPrompt"))
    }
}

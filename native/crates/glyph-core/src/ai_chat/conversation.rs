use serde_json::Value;

use super::input::canvas_system_prompt;
use super::timeline::Timeline;
use crate::ai_rig::history::AiChatHistoryDetail;
use crate::ai_rig::types::{
    AiAssistantMode, AiChatRequest, AiErrorEvent, AiMessage, AiMessageContextItem,
};
use crate::events::CoreEvent;

pub const SLOW_REPLY_MS: u64 = 3000;
const NAMING_JOB_PREFIX: &str = "naming:";
const USER: &str = "user";
const ASSISTANT: &str = "assistant";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ChatStatus {
    #[default]
    Ready,
    Submitted,
    Streaming,
    Failed(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivityKind {
    Thinking,
    Working,
    Writing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Activity {
    pub kind: ActivityKind,
    pub is_slow: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SendId(u64);

#[derive(Clone, Debug)]
pub struct ChatPrompt {
    pub text: String,
    pub profile_id: String,
    pub mode: AiAssistantMode,
    pub attachments: Vec<AiMessageContextItem>,
    pub context: Option<String>,
    pub context_manifest: Option<Value>,
}

#[derive(Clone, Debug)]
pub struct ChatSend {
    pub id: SendId,
    pub request: AiChatRequest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendError {
    EmptyPrompt,
    NoProfile,
    AwaitingReply,
}

#[derive(Debug, Default)]
enum Job {
    #[default]
    None,
    Starting(Vec<(CoreEvent, u64)>),
    Running(String),
}

#[derive(Debug, Default)]
pub struct Conversation {
    messages: Vec<AiMessage>,
    thread_id: Option<String>,
    status: ChatStatus,
    timeline: Timeline,
    mode: AiAssistantMode,
    waiting_since_ms: u64,
    job: Job,
    sends: u64,
}

fn job_id(event: &CoreEvent) -> Option<&str> {
    match event {
        CoreEvent::AiChunk(event) => Some(&event.job_id),
        CoreEvent::AiTool(event) => Some(&event.job_id),
        CoreEvent::AiDone(event) => Some(&event.job_id),
        CoreEvent::AiError(event) => Some(&event.job_id),
        _ => None,
    }
}

fn message(role: &str, content: &str, context: Vec<AiMessageContextItem>) -> AiMessage {
    AiMessage {
        role: role.to_string(),
        content: content.to_string(),
        context: (!context.is_empty()).then_some(context),
    }
}

impl Conversation {
    pub fn messages(&self) -> &[AiMessage] {
        &self.messages
    }

    pub fn status(&self) -> &ChatStatus {
        &self.status
    }

    pub fn timeline(&self) -> &Timeline {
        &self.timeline
    }

    pub fn thread_id(&self) -> Option<&str> {
        self.thread_id.as_deref()
    }

    pub fn is_awaiting_reply(&self) -> bool {
        matches!(self.status, ChatStatus::Submitted | ChatStatus::Streaming)
    }

    pub fn activity(&self, now_ms: u64) -> Option<Activity> {
        let is_working = !self.timeline.active_tools().is_empty();
        let is_slow = now_ms.saturating_sub(self.waiting_since_ms) >= SLOW_REPLY_MS;
        let (kind, is_slow) = match self.status {
            ChatStatus::Submitted if is_working => (ActivityKind::Working, is_slow),
            ChatStatus::Submitted => (ActivityKind::Thinking, is_slow),
            ChatStatus::Streaming if is_working => (ActivityKind::Working, false),
            ChatStatus::Streaming => (ActivityKind::Writing, false),
            ChatStatus::Ready | ChatStatus::Failed(_) => return None,
        };
        Some(Activity { kind, is_slow })
    }

    pub fn send(&mut self, prompt: ChatPrompt, now_ms: u64) -> Result<ChatSend, SendError> {
        let text = prompt.text.trim();
        if text.is_empty() {
            return Err(SendError::EmptyPrompt);
        }
        if prompt.profile_id.trim().is_empty() {
            return Err(SendError::NoProfile);
        }
        if self.is_awaiting_reply() {
            return Err(SendError::AwaitingReply);
        }
        let earlier = self.messages.iter().filter(|message| message.role == USER);
        let instructions = canvas_system_prompt(text, earlier.map(|message| &*message.content));
        self.messages.push(message(USER, text, prompt.attachments));
        let messages = instructions
            .map(|instructions| message("system", instructions, Vec::new()))
            .into_iter()
            .chain(self.messages.iter().filter_map(|message| {
                let content = message.content.trim();
                (!content.is_empty()).then(|| AiMessage {
                    content: content.to_string(),
                    ..message.clone()
                })
            }))
            .collect();
        self.messages.push(message(ASSISTANT, "", Vec::new()));
        self.status = ChatStatus::Submitted;
        self.timeline = Timeline::default();
        self.mode = prompt.mode;
        self.waiting_since_ms = now_ms;
        self.job = Job::Starting(Vec::new());
        self.sends += 1;
        Ok(ChatSend {
            id: SendId(self.sends),
            request: AiChatRequest {
                profile_id: prompt.profile_id.trim().to_string(),
                messages,
                thread_id: self.thread_id.clone(),
                mode: prompt.mode,
                context: prompt.context.filter(|context| !context.is_empty()),
                context_manifest: prompt.context_manifest,
                audit: true,
            },
        })
    }

    #[must_use = "a job that is no longer wanted has to be cancelled"]
    pub fn started(&mut self, id: SendId, job_id: &str) -> bool {
        if id.0 != self.sends || !matches!(self.job, Job::Starting(_)) {
            return false;
        }
        let started = std::mem::replace(&mut self.job, Job::Running(job_id.to_string()));
        self.thread_id.get_or_insert_with(|| job_id.to_string());
        if let Job::Starting(early) = started {
            for (event, at_ms) in early {
                self.apply(&event, at_ms);
            }
        }
        true
    }

    pub fn failed_to_start(&mut self, id: SendId, error: String) {
        if id.0 == self.sends && matches!(self.job, Job::Starting(_)) {
            self.finish(ChatStatus::Failed(error));
        }
    }

    pub fn apply(&mut self, event: &CoreEvent, now_ms: u64) -> bool {
        let Some(event_job) = job_id(event) else {
            return false;
        };
        if event_job.starts_with(NAMING_JOB_PREFIX) {
            return false;
        }
        match &mut self.job {
            Job::None => return false,
            Job::Starting(early) => {
                early.push((event.clone(), now_ms));
                return false;
            }
            Job::Running(running) if running != event_job => return false,
            Job::Running(_) => {}
        }
        match event {
            CoreEvent::AiChunk(chunk) => self.add_reply_text(&chunk.delta, now_ms),
            CoreEvent::AiTool(tool) if self.mode != AiAssistantMode::Chat => {
                self.timeline.add_tool(tool, now_ms);
            }
            CoreEvent::AiDone(_) => self.finish(ChatStatus::Ready),
            CoreEvent::AiError(AiErrorEvent { message, .. }) => {
                self.finish(ChatStatus::Failed(message.clone()));
            }
            _ => return false,
        }
        true
    }

    fn add_reply_text(&mut self, delta: &str, now_ms: u64) {
        self.status = ChatStatus::Streaming;
        if let Some(reply) = self.messages.last_mut() {
            reply.content.push_str(delta);
        }
        if self.mode != AiAssistantMode::Chat {
            self.timeline.add_text(delta, now_ms);
        }
    }

    fn finish(&mut self, status: ChatStatus) {
        self.status = status;
        self.job = Job::None;
        self.timeline.finish_tools();
    }

    #[must_use = "the returned job has to be cancelled"]
    pub fn stop(&mut self) -> Option<String> {
        let job = std::mem::take(&mut self.job);
        self.finish(ChatStatus::Ready);
        match job {
            Job::Running(job_id) => Some(job_id),
            Job::None | Job::Starting(_) => None,
        }
    }

    pub fn dismiss_error(&mut self) {
        if matches!(self.status, ChatStatus::Failed(_)) {
            self.status = ChatStatus::Ready;
        }
    }

    pub fn take_prompt_for_retry(&mut self, reply_index: usize) -> Option<String> {
        if self.is_awaiting_reply() {
            return None;
        }
        let earlier = self.messages.get(..reply_index)?;
        let index = earlier.iter().rposition(|message| message.role == USER)?;
        let prompt = self.messages[index].content.trim().to_string();
        self.messages.truncate(index);
        Some(prompt)
    }

    pub fn restore(&mut self, thread_id: &str, history: AiChatHistoryDetail) -> Option<String> {
        let running = self.stop();
        self.thread_id = Some(thread_id.to_string());
        self.timeline = Timeline::from_stored(&history.tool_events);
        self.messages = history
            .messages
            .into_iter()
            .filter(|message| message.role != "system" && !message.content.trim().is_empty())
            .collect();
        running
    }

    #[must_use = "the returned job has to be cancelled"]
    pub fn clear(&mut self) -> Option<String> {
        let running = self.stop();
        self.messages.clear();
        self.thread_id = None;
        self.timeline = Timeline::default();
        running
    }
}

#[cfg(test)]
#[path = "conversation_tests.rs"]
mod tests;

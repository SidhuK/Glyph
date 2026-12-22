use super::*;
use crate::ai_chat::timeline::TimelineEntry;
use crate::ai_rig::types::{AiChunkEvent, AiDoneEvent, AiToolEvent};

fn prompt(text: &str) -> ChatPrompt {
    ChatPrompt {
        text: text.to_string(),
        profile_id: "p1".to_string(),
        mode: AiAssistantMode::Create,
        attachments: Vec::new(),
        context: Some(String::new()),
        context_manifest: None,
    }
}

fn chunk(job_id: &str, delta: &str) -> CoreEvent {
    CoreEvent::AiChunk(AiChunkEvent {
        job_id: job_id.to_string(),
        delta: delta.to_string(),
    })
}

fn done(job_id: &str) -> CoreEvent {
    CoreEvent::AiDone(AiDoneEvent {
        job_id: job_id.to_string(),
        cancelled: false,
    })
}

fn tool(phase: &str) -> CoreEvent {
    CoreEvent::AiTool(AiToolEvent {
        job_id: "job".to_string(),
        tool: "search".to_string(),
        phase: phase.to_string(),
        at_ms: 7,
        call_id: None,
        payload: None,
        error: None,
    })
}

fn contents(messages: &[AiMessage]) -> Vec<(&str, &str)> {
    messages
        .iter()
        .map(|message| (&*message.role, &*message.content))
        .collect()
}

#[test]
fn events_before_the_job_id_is_known_are_kept() {
    let mut chat = Conversation::default();
    let sent = chat.send(prompt(" Hi "), 0).unwrap();
    assert_eq!(sent.request.context, None);
    assert!(!chat.apply(&chunk("naming:x", "Title"), 1));
    chat.apply(&chunk("other", "no"), 1);
    chat.apply(&chunk("job", "Hel"), 1);
    assert_eq!(chat.status(), &ChatStatus::Submitted);
    assert!(chat.started(sent.id, "job"));
    assert_eq!(chat.status(), &ChatStatus::Streaming);
    assert!(chat.apply(&chunk("job", "lo"), 2));
    assert!(chat.apply(&done("job"), 3));
    assert_eq!(chat.status(), &ChatStatus::Ready);
    assert_eq!(
        contents(chat.messages()),
        [("user", "Hi"), ("assistant", "Hello")]
    );
    assert_eq!(chat.thread_id(), Some("job"));

    let next = chat.send(prompt("More"), 4).unwrap();
    assert_eq!(next.request.thread_id.as_deref(), Some("job"));
    assert_eq!(
        contents(&next.request.messages),
        [("user", "Hi"), ("assistant", "Hello"), ("user", "More")]
    );
}

#[test]
fn a_reply_stopped_while_starting_is_cancelled_later() {
    let mut chat = Conversation::default();
    let first = chat.send(prompt("One"), 0).unwrap();
    assert_eq!(
        chat.send(prompt("Two"), 0).unwrap_err(),
        SendError::AwaitingReply
    );
    assert_eq!(chat.stop(), None);
    let second = chat.send(prompt("Two"), 0).unwrap();
    assert!(!chat.started(first.id, "old"));
    assert!(chat.started(second.id, "job"));
    assert_eq!(chat.stop().as_deref(), Some("job"));
    assert!(!chat.apply(&chunk("job", "late"), 1));
}

#[test]
fn tools_drive_the_activity_and_timeline() {
    let mut chat = Conversation::default();
    let sent = chat.send(prompt("Hi"), 0).unwrap();
    assert!(chat.started(sent.id, "job"));
    let activity = |chat: &Conversation, now| chat.activity(now).map(|a| (a.kind, a.is_slow));
    assert_eq!(activity(&chat, 10), Some((ActivityKind::Thinking, false)));
    assert_eq!(activity(&chat, 3000), Some((ActivityKind::Thinking, true)));
    chat.apply(&tool("call"), 20);
    assert_eq!(activity(&chat, 30), Some((ActivityKind::Working, false)));
    chat.apply(&tool("error"), 30);
    chat.apply(&chunk("job", "a"), 100);
    chat.apply(&chunk("job", "b"), 1000);
    chat.apply(&chunk("job", "c"), 1901);
    assert_eq!(activity(&chat, 9000), Some((ActivityKind::Writing, false)));
    assert_eq!(
        chat.timeline().entries(),
        [
            TimelineEntry::ToolFailed {
                tool: "search".to_string(),
                at_ms: 7
            },
            TimelineEntry::Text {
                text: "ab".to_string(),
                at_ms: 1000
            },
            TimelineEntry::Text {
                text: "c".to_string(),
                at_ms: 1901
            },
        ]
    );
}

#[test]
fn retry_goes_back_to_the_prompt() {
    let mut chat = Conversation::default();
    let sent = chat.send(prompt("Hi"), 0).unwrap();
    chat.failed_to_start(sent.id, "offline".to_string());
    assert_eq!(chat.status(), &ChatStatus::Failed("offline".to_string()));
    assert_eq!(chat.take_prompt_for_retry(0), None);
    assert_eq!(chat.take_prompt_for_retry(1).as_deref(), Some("Hi"));
    assert!(chat.messages().is_empty());
    chat.dismiss_error();
    assert_eq!(chat.status(), &ChatStatus::Ready);
}

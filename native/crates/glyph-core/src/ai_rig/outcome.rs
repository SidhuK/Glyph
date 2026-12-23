use tokio::task::JoinHandle;

use super::types::{AiErrorEvent, AiStoredToolEvent};
use crate::{app_core::stopped, Core};

const WRAPPERS: [&str; 7] = [
    "CompletionError: ",
    "HttpError: ",
    "ProviderError: ",
    "ResponseError: ",
    "Http client error: ",
    "SSE Error: ",
    "PromptError: ",
];
const TOOL_WRAPPERS: [&str; 2] = ["Toolset error: ", "ToolCallError: "];

pub type RunResult = Result<(String, bool, Vec<AiStoredToolEvent>), RunFailure>;

#[derive(Debug, Default)]
pub struct RunFailure {
    pub message: String,
    pub reply: String,
    pub tool_events: Vec<AiStoredToolEvent>,
}

impl RunFailure {
    pub fn after(message: String, reply: String, tool_events: Vec<AiStoredToolEvent>) -> Self {
        Self {
            message,
            reply,
            tool_events,
        }
    }

    pub fn has_output(&self) -> bool {
        !self.reply.is_empty() || !self.tool_events.is_empty()
    }
}

impl From<String> for RunFailure {
    fn from(message: String) -> Self {
        Self {
            message,
            ..Self::default()
        }
    }
}

pub fn report_if_stopped(core: &Core, job_id: &str, answering: JoinHandle<()>) {
    let (watching, job_id) = (core.clone(), job_id.to_string());
    core.spawn(async move {
        if let Err(error) = answering.await {
            let message = stopped(error);
            tracing::error!(%job_id, %message, "an answer of the assistant stopped");
            watching.ai().finish(&job_id);
            watching.emit(AiErrorEvent { job_id, message });
        }
    });
}

fn unwrapped<'a>(message: &'a str, wrappers: &[&str]) -> &'a str {
    let mut inner = message;
    while let Some(rest) = wrappers.iter().find_map(|name| inner.strip_prefix(name)) {
        inner = rest;
    }
    inner
}

pub fn provider_message(message: &str) -> String {
    unwrapped(message, &WRAPPERS).to_string()
}

pub fn tool_failure(output: &str) -> Option<String> {
    let Ok(answer) = serde_json::from_str::<serde_json::Value>(output.trim()) else {
        return Some(unwrapped(output, &TOOL_WRAPPERS).to_string());
    };
    if let serde_json::Value::String(text) = &answer {
        return tool_failure(text);
    }
    if answer.get("ok").and_then(serde_json::Value::as_bool) == Some(true) {
        return None;
    }
    let error = answer.get("error").and_then(serde_json::Value::as_str);
    Some(error.unwrap_or(output).to_string())
}

#[cfg(test)]
mod tests {
    use futures_util::StreamExt as _;

    use super::*;
    use crate::events::CoreEvent;

    #[test]
    fn a_tool_that_returns_an_error_has_failed() {
        let missing = "Toolset error: ToolCallError: ToolCallError: No such file";
        assert_eq!(tool_failure(missing).as_deref(), Some("No such file"));
        let refused = r#"{"ok":false,"error":"file already exists"}"#;
        assert_eq!(
            tool_failure(refused).as_deref(),
            Some("file already exists")
        );
        let note = r#"{"ok":true,"payload":{"text":"{\"error\":\"in a note\"}"}}"#;
        assert_eq!(tool_failure(note), None);
    }

    #[test]
    fn a_tool_answer_sent_as_text_is_read() {
        let as_text = |answer: &str| serde_json::to_string(answer).unwrap();
        let written = as_text(r#"{"ok":true,"payload":{"path":"Plan.md"}}"#);
        assert_eq!(tool_failure(&written), None);
        let refused = as_text(r#"{"ok":false,"error":"file already exists"}"#);
        assert_eq!(
            tool_failure(&refused).as_deref(),
            Some("file already exists")
        );
    }

    #[test]
    fn an_answer_that_panics_ends_with_an_error() {
        let core = crate::test_support::TestCore::new();
        let mut events = core.subscribe();
        core.ai().register("job");
        core.ai().mark_replied("job");
        report_if_stopped(
            &core,
            "job",
            core.spawn(async { panic!("while answering") }),
        );
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let told = runtime.block_on(events.next()).unwrap();
        assert!(matches!(told.event, CoreEvent::AiError(error) if error.job_id == "job"));
        assert!(!core.ai().has_replied("job"));
    }

    #[test]
    fn a_provider_error_is_shown_without_its_wrappers() {
        let wrapped = "CompletionError: ResponseError: Http client error: Out of memory";
        assert_eq!(provider_message(wrapped), "Out of memory");
    }
}

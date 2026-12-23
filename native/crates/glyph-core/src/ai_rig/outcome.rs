use super::types::AiStoredToolEvent;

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
    use super::*;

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
    fn a_provider_error_is_shown_without_its_wrappers() {
        let wrapped = "CompletionError: ResponseError: Http client error: Out of memory";
        assert_eq!(provider_message(wrapped), "Out of memory");
    }
}

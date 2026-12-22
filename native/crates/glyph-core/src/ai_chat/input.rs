use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

pub const CANVAS_COMMAND: &str = "/canvas";
const CANVAS_SYSTEM_PROMPT: &str = include_str!("canvas_prompt.md");

static ADD_COMMAND: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|\s)(/add\s*([\w\-./ ]*))$").expect("add command pattern compiles")
});
static MENTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|\s)(@([\w\-./ ]*))$").expect("mention pattern compiles"));

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddTrigger {
    pub range: Range<usize>,
    pub query: String,
}

fn is_canvas_command(text: &str) -> bool {
    let text = text.trim_start();
    let is_named = text
        .get(..CANVAS_COMMAND.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(CANVAS_COMMAND));
    is_named
        && text[CANVAS_COMMAND.len()..]
            .chars()
            .next()
            .is_none_or(char::is_whitespace)
}

pub fn canvas_system_prompt<'a>(
    text: &str,
    earlier_user_messages: impl IntoIterator<Item = &'a str>,
) -> Option<&'static str> {
    let uses_canvas =
        is_canvas_command(text) || earlier_user_messages.into_iter().any(is_canvas_command);
    uses_canvas.then_some(CANVAS_SYSTEM_PROMPT)
}

pub fn is_canvas_command_query(input: &str) -> bool {
    input.starts_with('/')
        && !input.contains(char::is_whitespace)
        && CANVAS_COMMAND.starts_with(&input.to_lowercase())
}

pub fn parse_add_trigger(input: &str) -> Option<AddTrigger> {
    let found = ADD_COMMAND
        .captures(input)
        .or_else(|| MENTION.captures(input))?;
    Some(AddTrigger {
        range: found.get(1)?.start()..input.len(),
        query: found[2].trim().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_canvas_command_keeps_its_prompt_for_the_thread() {
        assert!(canvas_system_prompt("/Canvas a plan", []).is_some());
        assert!(canvas_system_prompt("and more", ["/canvas"]).is_some());
        assert!(canvas_system_prompt("/canvases", ["hello"]).is_none());
        assert!(is_canvas_command_query("/CAN"));
        assert!(is_canvas_command_query("/"));
        assert!(!is_canvas_command_query("/canvas x"));
    }

    #[test]
    fn finds_the_attachment_being_typed() {
        let trigger =
            |input| parse_add_trigger(input).map(|found| (found.range.start, found.query));
        assert_eq!(trigger("look at @Work/pl"), Some((8, "Work/pl".into())));
        assert_eq!(trigger("/add Notes"), Some((0, "Notes".into())));
        assert_eq!(trigger("mail a@b"), None);
    }
}

use std::ops::Range;

use glyph_core::ai_chat::{AddTrigger, is_canvas_command_query, parse_add_trigger};
use gpui::SharedString;
use gpui_component::input::InputContent;

pub fn own_text(content: &InputContent) -> String {
    let text = content.text();
    let mut own = String::with_capacity(text.len());
    let mut from = 0;
    for span in content.tokens() {
        own.push_str(&text[from..span.range().start]);
        from = span.range().end;
    }
    own.push_str(&text[from..]);
    own
}

pub fn add_trigger(content: &InputContent) -> Option<AddTrigger> {
    let from = content.tokens().last().map_or(0, |span| span.range().end);
    let trigger = parse_add_trigger(&content.text()[from..])?;
    Some(AddTrigger {
        range: from + trigger.range.start..from + trigger.range.end,
        ..trigger
    })
}

pub fn offers_canvas(content: &InputContent) -> bool {
    content.tokens().is_empty() && is_canvas_command_query(content.text())
}

pub fn chip_with_space(content: &InputContent, id: &SharedString) -> Option<Range<usize>> {
    let span = content
        .tokens()
        .iter()
        .find(|span| span.token().id() == id)?;
    let Range { start, end } = span.range();
    let text = content.text();
    let spaces = |text: &str| text.len() - text.trim_start_matches([' ', '\t']).len();
    let after = spaces(&text[end..]);
    let has_space_before = start == 0 || text[..start].ends_with(char::is_whitespace);
    let end = if has_space_before { end + after } else { end };
    Some(start..end)
}

pub fn mention_start(content: &InputContent) -> Option<(Range<usize>, &'static str)> {
    let text = content.text();
    let end = text.len();
    if add_trigger(content).is_some_and(|trigger| text[trigger.range].starts_with('@')) {
        return None;
    }
    if text.trim_end().is_empty() {
        return Some((0..end, "@"));
    }
    let ends_with_space = text.ends_with(char::is_whitespace);
    Some((end..end, if ends_with_space { "@" } else { " @" }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::composer::chips::token_of;
    use glyph_core::ai_chat::ContextKind;

    fn content(before: &str, path: &str, after: &str) -> InputContent {
        let token = token_of(ContextKind::File, path);
        let range = before.len()..before.len() + token.text().len();
        let text = format!("{before}{}{after}", token.text());
        InputContent::new(text)
            .with_token(range, token)
            .expect("the token fits")
    }

    #[test]
    fn chips_are_not_part_of_the_question() {
        let draft = content("compare ", "Work/Plan.md", " with this");
        assert_eq!(own_text(&draft), "compare  with this");
        assert_eq!(add_trigger(&draft), None);
        let draft = content("", "Work/Plan.md", " and @Da");
        let trigger = add_trigger(&draft).expect("a mention is typed");
        assert_eq!(trigger.query, "Da");
        assert_eq!(&draft.text()[trigger.range], "@Da");
        assert!(!offers_canvas(&content("", "Plan.md", "")));
        assert!(offers_canvas(&InputContent::new("/ca")));
    }

    #[test]
    fn removing_a_chip_leaves_one_space() {
        let removed = |before: &str, after: &str| {
            let draft = content(before, "Plan.md", after);
            let id = draft.tokens()[0].token().id().clone();
            let mut text = draft.text().to_string();
            text.replace_range(chip_with_space(&draft, &id).expect("the chip"), "");
            text
        };
        assert_eq!(removed("a ", " b"), "a b");
        assert_eq!(removed("", " b"), "b");
        assert_eq!(removed("a", " b"), "a b");
    }

    #[test]
    fn the_mention_button_starts_one_mention() {
        let start = |text: &str| {
            let draft = InputContent::new(text.to_owned());
            mention_start(&draft).map(|(range, added)| format!("{}{added}", &text[..range.start]))
        };
        assert_eq!(start("  "), Some("@".into()));
        assert_eq!(start("see"), Some("see @".into()));
        assert_eq!(start("see "), Some("see @".into()));
        assert_eq!(start("see @Wo"), None);
    }
}

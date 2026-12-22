use std::collections::VecDeque;

use super::DeeplinkErrorPayload;
use crate::ui_text::UiText;

const REMEMBERED_IDS: usize = 256;

#[derive(Debug, Default)]
pub struct DeeplinkInbox {
    seen: VecDeque<u64>,
}

impl DeeplinkInbox {
    pub fn is_new(&mut self, id: u64) -> bool {
        if self.seen.contains(&id) {
            return false;
        }
        if self.seen.len() == REMEMBERED_IDS {
            self.seen.pop_front();
        }
        self.seen.push_back(id);
        true
    }
}

impl DeeplinkErrorPayload {
    pub fn message(&self, text: &dyn UiText) -> String {
        let key = match self.code {
            "space_not_found" => "spaceNotFound",
            "note_not_found" => "noteNotFound",
            "note_not_markdown" => "noteNotMarkdown",
            _ => "malformed",
        };
        text.text(&format!("shell:deeplink.{key}"), &[])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_text::EnglishText;

    #[test]
    fn an_event_replayed_from_the_queue_runs_once() {
        let mut inbox = DeeplinkInbox::default();
        assert!(inbox.is_new(1));
        assert!(!inbox.is_new(1));
        for id in 2..=REMEMBERED_IDS as u64 + 1 {
            assert!(inbox.is_new(id));
        }
        assert!(inbox.is_new(1));
    }

    #[test]
    fn errors_have_their_own_text() {
        let message = |code| DeeplinkErrorPayload { id: 1, code }.message(&EnglishText);
        assert_eq!(message("note_not_found"), "That note could not be found.");
        assert_eq!(message("other"), "This Glyph link is not valid.");
    }
}

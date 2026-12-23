use markraft_gpui::{EditorMessage, EditorMessages};

use crate::i18n::{translate, translate_optional};

fn key(message: EditorMessage) -> String {
    let name = message.key().trim_start_matches("editor.");
    let mut words = name.split('-');
    let mut key = format!("editor:messages.{}", words.next().unwrap_or_default());
    for word in words {
        let (first, rest) = word.split_at(1);
        key.push_str(&first.to_ascii_uppercase());
        key.push_str(rest);
    }
    key
}

pub fn editor_messages() -> EditorMessages {
    EditorMessages::new(|message, values| {
        let key = key(message);
        if translate_optional(&key).is_none() {
            return EditorMessages::ENGLISH.format(message, values);
        }
        let values = values
            .iter()
            .map(|(name, value)| (*name, (*value).to_owned()));
        translate(&key, None, &values.collect::<Vec<_>>()).to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_message_but_the_callout_names_has_a_text() {
        for message in EditorMessage::ALL {
            let is_callout_name = message.key().starts_with("editor.callout-");
            assert_eq!(
                translate_optional(&key(*message)).is_none(),
                is_callout_name,
                "{message:?}"
            );
        }
        let messages = editor_messages();
        let text = messages.format(
            EditorMessage::ImageStatus,
            &[("status", "a"), ("name", "b")],
        );
        assert_eq!(text, "a: b");
    }
}

use gpui::{Action as _, App, KeyBinding, NoAction, Unbind};
use markraft_gpui as markraft;

use super::{previews::CANVAS_CONTEXT, raw, vim};

const CONTEXT: Option<&str> = Some("Markraft");
const UNUSED: [&str; 8] = [
    "cmd-0",
    "cmd-1",
    "cmd-2",
    "cmd-3",
    "cmd-4",
    "cmd-5",
    "cmd-6",
    "cmd-enter",
];

const FIELD_CONTEXT: &str = "NoteProperties > Input";
const FIELD_KEYS: [&str; 4] = ["tab", "shift-tab", "up", "down"];
pub const READING: &str = "reading";
const READING_CONTEXT: &str = "GlyphNote && reading > Markraft";
const CANVAS_KEYS: [&str; 5] = ["up", "down", "left", "right", "enter"];

pub fn init(cx: &mut App) {
    #[cfg(all(target_os = "macos", not(test)))]
    markraft::use_system_pasteboard(cx);
    markraft::bind_keys(cx);
    vim::bind_keys(cx);
    raw::init(cx);
    cx.bind_keys(UNUSED.map(|keys| KeyBinding::new(keys, NoAction {}, CONTEXT)));
    cx.bind_keys(CANVAS_KEYS.map(|keys| KeyBinding::new(keys, NoAction {}, Some(CANVAS_CONTEXT))));
    cx.bind_keys(FIELD_KEYS.map(|keys| KeyBinding::new(keys, NoAction {}, Some(FIELD_CONTEXT))));
    cx.bind_keys([
        KeyBinding::new("cmd-alt-0", markraft::Paragraph, CONTEXT),
        KeyBinding::new("cmd-alt-1", markraft::Heading, CONTEXT),
        KeyBinding::new("cmd-alt-2", markraft::Heading2, CONTEXT),
        KeyBinding::new("cmd-alt-3", markraft::Heading3, CONTEXT),
        KeyBinding::new("cmd-alt-4", markraft::Heading4, CONTEXT),
        KeyBinding::new("cmd-alt-5", markraft::Heading5, CONTEXT),
        KeyBinding::new("cmd-alt-6", markraft::Heading6, CONTEXT),
        KeyBinding::new("cmd-y", markraft::Redo, CONTEXT),
        KeyBinding::new("shift-home", markraft::SelectHome, CONTEXT),
        KeyBinding::new("shift-end", markraft::SelectEnd, CONTEXT),
    ]);
    cx.bind_keys(
        [
            ("cmd-shift-b", markraft::Quote.name()),
            ("cmd-alt-1", markraft::Heading.name()),
            ("cmd-alt-2", markraft::Heading2.name()),
            ("cmd-alt-3", markraft::Heading3.name()),
            ("cmd-alt-4", markraft::Heading4.name()),
            ("cmd-alt-5", markraft::Heading5.name()),
            ("cmd-alt-6", markraft::Heading6.name()),
        ]
        .map(|(keys, name)| KeyBinding::new(keys, Unbind(name.into()), Some(READING_CONTEXT))),
    );
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use gpui::{Action, KeyContext, Keystroke};

    use super::*;
    use crate::commands::{self, Command, RunCommand};

    #[gpui::test]
    fn formatting_keys_leave_app_shortcuts_alone_while_reading(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            commands::init(HashMap::new(), cx);
            init(cx);
            let first = |note: &str, keys: &'static str| -> Box<dyn Action> {
                let places = ["GlyphSpace", note, "Markraft"];
                let places = places.map(|place| KeyContext::parse(place).unwrap());
                let keys = [Keystroke::parse(keys).unwrap()];
                let keymap = cx.key_bindings();
                let (found, _) = keymap.borrow().bindings_for_input(&keys, &places);
                found[0].action().boxed_clone()
            };
            let writing = first("GlyphNote", "cmd-shift-b");
            assert!(writing.partial_eq(&markraft::Quote));
            for (keys, command) in [
                ("cmd-shift-b", Command::ToggleSidebar),
                ("cmd-alt-2", Command::ActivateTab2),
            ] {
                let reading = first("GlyphNote reading", keys);
                assert!(reading.partial_eq(&RunCommand(command)), "{keys}");
            }
        });
    }
}

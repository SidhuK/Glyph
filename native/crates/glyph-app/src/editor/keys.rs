use gpui::{App, KeyBinding, NoAction};
use markraft_gpui as markraft;

use super::{note::bind_vim_keys, previews::CANVAS_CONTEXT, raw};

const CONTEXT: Option<&str> = Some("Markraft");
const UNUSED: [&str; 9] = [
    "cmd-0",
    "cmd-1",
    "cmd-2",
    "cmd-3",
    "cmd-4",
    "cmd-5",
    "cmd-6",
    "cmd-shift-b",
    "cmd-enter",
];

const FIELD_CONTEXT: &str = "NoteProperties > Input";
const FIELD_KEYS: [&str; 4] = ["tab", "shift-tab", "up", "down"];
const CANVAS_KEYS: [&str; 5] = ["up", "down", "left", "right", "enter"];

pub fn init(cx: &mut App) {
    #[cfg(all(target_os = "macos", not(test)))]
    markraft::use_system_pasteboard(cx);
    markraft::bind_keys(cx);
    markraft_vim::bind_keys(cx);
    bind_vim_keys(cx);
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
}

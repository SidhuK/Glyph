use gpui::{Action, App, KeyBinding, Keystroke};

use super::key::Key;

const COMMANDS: Option<&str> = Some("Markraft && vim_mode && vim_mode != insert && !vim_composing");
const TYPING: Option<&str> =
    Some("Markraft && vim_mode == insert && !typeahead && !suggesting && !vim_composing");
const COMMAND_KEYS: [&str; 40] = [
    "escape",
    "enter",
    "backspace",
    "delete",
    "tab",
    "left",
    "right",
    "up",
    "down",
    "home",
    "end",
    "pageup",
    "pagedown",
    "ctrl-[",
    "ctrl-a",
    "ctrl-b",
    "ctrl-c",
    "ctrl-d",
    "ctrl-e",
    "ctrl-f",
    "ctrl-g",
    "ctrl-h",
    "ctrl-i",
    "ctrl-j",
    "ctrl-k",
    "ctrl-l",
    "ctrl-m",
    "ctrl-n",
    "ctrl-o",
    "ctrl-p",
    "ctrl-q",
    "ctrl-r",
    "ctrl-s",
    "ctrl-t",
    "ctrl-u",
    "ctrl-v",
    "ctrl-w",
    "ctrl-x",
    "ctrl-y",
    "ctrl-z",
];
const TYPING_KEYS: [&str; 9] = [
    "escape", "ctrl-[", "ctrl-c", "ctrl-w", "ctrl-u", "ctrl-r", "ctrl-o", "ctrl-t", "ctrl-d",
];

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = glyph_vim, no_json)]
pub struct VimKey(pub Key);

fn bind(keys: &'static str, context: Option<&'static str>) -> Option<KeyBinding> {
    let key = Key::pressed(&Keystroke::parse(keys).ok()?)?;
    Some(KeyBinding::new(keys, VimKey(key), context))
}

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys(COMMAND_KEYS.iter().filter_map(|keys| bind(keys, COMMANDS)));
    cx.bind_keys(TYPING_KEYS.iter().filter_map(|keys| bind(keys, TYPING)));
}

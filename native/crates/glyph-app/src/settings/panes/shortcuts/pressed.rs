use glyph_core::shortcuts::{Shortcut, shortcut_from_key_press};
use gpui::{Keystroke, Modifiers};

use crate::commands::shifted_digit;

fn browser_key(key: &str) -> String {
    match key {
        "up" => "ArrowUp".to_owned(),
        "down" => "ArrowDown".to_owned(),
        "left" => "ArrowLeft".to_owned(),
        "right" => "ArrowRight".to_owned(),
        "space" => " ".to_owned(),
        "pageup" => "PageUp".to_owned(),
        "pagedown" => "PageDown".to_owned(),
        key => key.to_owned(),
    }
}

pub(super) fn held(modifiers: &Modifiers) -> Shortcut {
    Shortcut {
        key: String::new(),
        meta: modifiers.platform,
        ctrl: modifiers.control,
        alt: modifiers.alt,
        shift: modifiers.shift,
    }
}

pub(super) fn pressed(key: &Keystroke, held_modifiers: &Modifiers) -> Shortcut {
    let modifiers = key.modifiers | *held_modifiers;
    let digit = shifted_digit(&key.key).filter(|_| modifiers.shift);
    let code = digit.map(|digit| format!("Digit{digit}"));
    let press = Shortcut {
        key: browser_key(&key.key),
        ..held(&modifiers)
    };
    shortcut_from_key_press(&press, &code.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recorded(keystroke: &'static str, shift: bool) -> String {
        let held = Modifiers {
            shift,
            ..Modifiers::default()
        };
        let shortcut = pressed(&Keystroke::parse(keystroke).unwrap(), &held);
        glyph_core::shortcuts::format_shortcut(&shortcut)
    }

    #[test]
    fn records_the_same_keys_as_the_browser_did() {
        assert_eq!(recorded("cmd-k", false), "⌘K");
        assert_eq!(recorded("cmd-shift-k", true), "⌘⇧K");
        assert_eq!(recorded("cmd-!", true), "⌘⇧1");
        assert_eq!(recorded("cmd-{", true), "⌘⇧{");
        assert_eq!(recorded("ctrl-up", false), "⌃↑");
    }
}

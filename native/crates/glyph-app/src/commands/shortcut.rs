use gpui::SharedString;

use super::manifest::DefaultShortcut;

const SHIFTED_SYMBOLS: [(&str, &str); 21] = [
    ("[", "{"),
    ("]", "}"),
    (",", "<"),
    (".", ">"),
    ("/", "?"),
    (";", ":"),
    ("'", "\""),
    ("\\", "|"),
    ("-", "_"),
    ("=", "+"),
    ("`", "~"),
    ("1", "!"),
    ("2", "@"),
    ("3", "#"),
    ("4", "$"),
    ("5", "%"),
    ("6", "^"),
    ("7", "&"),
    ("8", "*"),
    ("9", "("),
    ("0", ")"),
];

pub fn shifted_digit(symbol: &str) -> Option<&'static str> {
    SHIFTED_SYMBOLS
        .iter()
        .filter(|(plain, _)| plain.starts_with(|key: char| key.is_ascii_digit()))
        .find_map(|(digit, shifted)| (*shifted == symbol).then_some(*digit))
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Shortcut {
    pub meta: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: SharedString,
}

impl From<DefaultShortcut> for Shortcut {
    fn from(shortcut: DefaultShortcut) -> Self {
        Self {
            meta: shortcut.meta,
            ctrl: shortcut.ctrl,
            alt: shortcut.alt,
            shift: shortcut.shift,
            key: normalize_key(shortcut.key).into(),
        }
    }
}

pub fn normalize_key(key: &str) -> String {
    let trimmed = if key == " " { key } else { key.trim() };
    match trimmed.to_lowercase().as_str() {
        " " | "space" => "Space".to_owned(),
        "arrowdown" => "ArrowDown".to_owned(),
        "arrowleft" => "ArrowLeft".to_owned(),
        "arrowright" => "ArrowRight".to_owned(),
        "arrowup" => "ArrowUp".to_owned(),
        "esc" | "escape" => "Escape".to_owned(),
        "return" | "enter" => "Enter".to_owned(),
        "del" | "delete" => "Delete".to_owned(),
        lowered if trimmed.chars().count() == 1 => lowered.to_owned(),
        _ => {
            let mut letters = trimmed.chars();
            let first = letters.next().into_iter().flat_map(char::to_uppercase);
            first.chain(letters).collect()
        }
    }
}

impl Shortcut {
    pub fn parts(&self) -> Vec<SharedString> {
        let modifiers = [
            (self.meta, "⌘"),
            (self.ctrl, "⌃"),
            (self.alt, "⌥"),
            (self.shift, "⇧"),
        ];
        let held = modifiers.iter().filter(|(held, _)| *held);
        held.map(|(_, symbol)| SharedString::from(*symbol))
            .chain([self.key_label()])
            .collect()
    }

    pub fn label(&self) -> SharedString {
        self.parts().concat().into()
    }

    fn key_label(&self) -> SharedString {
        match self.key.as_ref() {
            "Enter" => "↩".into(),
            "Escape" => "esc".into(),
            "ArrowUp" => "↑".into(),
            "ArrowDown" => "↓".into(),
            "ArrowLeft" => "←".into(),
            "ArrowRight" => "→".into(),
            "Backspace" => "⌫".into(),
            "Tab" => "⇥".into(),
            key if key.chars().count() == 1 => key.to_uppercase().into(),
            key => key.to_owned().into(),
        }
    }

    pub fn keystrokes(&self) -> Vec<String> {
        let canonical = self.keystroke(self.shift, &self.key_name());
        let shifted = SHIFTED_SYMBOLS
            .iter()
            .find(|(plain, shifted)| self.shift && (self.key == *plain || self.key == *shifted))
            .map(|(_, shifted)| self.keystroke(false, shifted));
        shifted.into_iter().chain([canonical]).collect()
    }

    fn keystroke(&self, shift: bool, key: &str) -> String {
        let modifiers = [
            (self.meta, "cmd-"),
            (self.ctrl, "ctrl-"),
            (self.alt, "alt-"),
            (shift, "shift-"),
        ];
        let held = modifiers.iter().filter(|(held, _)| *held);
        held.map(|(_, name)| *name).chain([key]).collect()
    }

    fn key_name(&self) -> String {
        match self.key.as_ref() {
            "ArrowDown" => "down".to_owned(),
            "ArrowLeft" => "left".to_owned(),
            "ArrowRight" => "right".to_owned(),
            "ArrowUp" => "up".to_owned(),
            key => key.to_lowercase(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shortcut(modifiers: &str, key: &str) -> Shortcut {
        Shortcut {
            meta: modifiers.contains('m'),
            ctrl: modifiers.contains('c'),
            alt: modifiers.contains('a'),
            shift: modifiers.contains('s'),
            key: normalize_key(key).into(),
        }
    }

    #[test]
    fn shows_mac_symbols() {
        assert_eq!(shortcut("ms", "a").label(), "⌘⇧A");
        assert_eq!(shortcut("mcas", "Return").label(), "⌘⌃⌥⇧↩");
    }

    #[test]
    fn builds_keystrokes_including_shifted_symbols() {
        assert_eq!(shortcut("ma", "1").keystrokes(), ["cmd-alt-1"]);
        assert_eq!(shortcut("ms", "[").keystrokes(), ["cmd-{", "cmd-shift-["]);
        assert_eq!(shortcut("ms", "{").keystrokes()[0], "cmd-{");
        assert_eq!(shortcut("ms", "1").keystrokes()[0], "cmd-!");
        assert_eq!(shortcut("m", "arrowup").keystrokes(), ["cmd-up"]);
    }
}

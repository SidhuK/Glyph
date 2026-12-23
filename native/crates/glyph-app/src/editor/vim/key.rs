use gpui::Keystroke;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Char(char),
    Arrow(char),
    Ctrl(char),
    Enter,
    Escape,
    Backspace,
    Delete,
    Tab,
    Nothing,
}

impl Key {
    pub fn pressed(stroke: &Keystroke) -> Option<Self> {
        let modifiers = stroke.modifiers;
        if modifiers.platform || modifiers.function {
            return None;
        }
        if modifiers.control {
            return match stroke.key.as_str() {
                "[" | "c" | "escape" => Some(Self::Escape),
                "space" => Some(Self::Char('W')),
                "backspace" => Some(Self::Char('B')),
                key => one(key).map(Self::Ctrl),
            };
        }
        let named = match stroke.key.as_str() {
            "enter" => Self::Enter,
            "escape" => Self::Escape,
            "backspace" => Self::Backspace,
            "delete" => Self::Delete,
            "tab" => Self::Tab,
            "space" => Self::Char(' '),
            "left" => Self::Arrow('h'),
            "right" => Self::Arrow('l'),
            "up" => Self::Arrow('k'),
            "down" => Self::Arrow('j'),
            "home" => Self::Char('0'),
            "end" => Self::Char('$'),
            "pageup" => Self::Ctrl('b'),
            "pagedown" => Self::Ctrl('f'),
            "insert" => Self::Char('i'),
            key => {
                let typed = stroke.key_char.as_deref().and_then(one);
                let upper = |letter: char| match modifiers.shift {
                    true => letter.to_ascii_uppercase(),
                    false => letter,
                };
                return typed.or_else(|| one(key).map(upper)).map(Self::Char);
            }
        };
        Some(named)
    }
}

fn one(text: &str) -> Option<char> {
    let mut letters = text.chars();
    letters.next().filter(|_| letters.next().is_none())
}

pub fn keys_of(text: &str) -> Vec<Key> {
    let mut keys = Vec::new();
    let mut rest = text;
    while let Some(letter) = rest.chars().next() {
        let named = rest.strip_prefix('<').and_then(|rest| {
            let (name, rest) = rest.split_once('>')?;
            Some((named(name)?, rest))
        });
        let (key, after) = named.unwrap_or((Key::typed(letter), &rest[letter.len_utf8()..]));
        keys.push(key);
        rest = after;
    }
    keys
}

fn named(name: &str) -> Option<Key> {
    let name = name.to_ascii_lowercase();
    Some(match name.as_str() {
        "esc" => Key::Escape,
        "cr" | "enter" | "return" => Key::Enter,
        "bs" => Key::Backspace,
        "del" => Key::Delete,
        "tab" => Key::Tab,
        "space" => Key::Char(' '),
        "lt" => Key::Char('<'),
        "left" => Key::Arrow('h'),
        "right" => Key::Arrow('l'),
        "up" => Key::Arrow('k'),
        "down" => Key::Arrow('j'),
        "nop" => Key::Nothing,
        _ => match one(name.strip_prefix("c-")?)? {
            '[' | 'c' => Key::Escape,
            letter => Key::Ctrl(letter),
        },
    })
}

impl Key {
    fn typed(letter: char) -> Self {
        match letter {
            '\n' => Self::Enter,
            '\t' => Self::Tab,
            '\u{1b}' => Self::Escape,
            letter => Self::Char(letter),
        }
    }
}

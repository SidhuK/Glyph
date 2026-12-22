use super::{normalize_shortcut_key, Shortcut};

pub fn key_glyph(key: &str) -> Option<&'static str> {
    Some(match key {
        "Enter" => "↩",
        "Escape" => "esc",
        "ArrowUp" => "↑",
        "ArrowDown" => "↓",
        "ArrowLeft" => "←",
        "ArrowRight" => "→",
        "Backspace" => "⌫",
        "Tab" => "⇥",
        _ => return None,
    })
}

pub fn format_shortcut_parts(shortcut: &Shortcut) -> Vec<String> {
    let key = normalize_shortcut_key(&shortcut.key);
    let label = match key_glyph(&key) {
        Some(glyph) => glyph.to_string(),
        None if key.chars().count() == 1 => key.to_uppercase(),
        None => key,
    };
    [
        (shortcut.meta, "⌘"),
        (shortcut.ctrl, "⌃"),
        (shortcut.alt, "⌥"),
        (shortcut.shift, "⇧"),
    ]
    .into_iter()
    .filter(|(is_pressed, _)| *is_pressed)
    .map(|(_, symbol)| symbol.to_string())
    .chain(std::iter::once(label))
    .collect()
}

pub fn format_shortcut(shortcut: &Shortcut) -> String {
    format_shortcut_parts(shortcut).concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_modifiers_and_named_keys() {
        let shortcut = Shortcut {
            key: "arrowleft".to_string(),
            meta: true,
            shift: true,
            ..Default::default()
        };
        assert_eq!(format_shortcut(&shortcut), "⌘⇧←");
        let letter = Shortcut {
            key: "k".to_string(),
            ctrl: true,
            alt: true,
            ..Default::default()
        };
        assert_eq!(format_shortcut_parts(&letter), ["⌃", "⌥", "K"]);
    }
}

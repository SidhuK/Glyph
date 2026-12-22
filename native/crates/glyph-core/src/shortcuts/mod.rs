pub mod commands;
pub mod display;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use commands::{
    command_definition, command_definitions, command_for_menu_id, shortcut_action,
    shortcut_actions, AppCommand, CommandCategory, CommandContext, SHORTCUT_CATEGORIES,
};
pub use display::{format_shortcut, format_shortcut_parts, key_glyph};

const MODIFIER_KEYS: [&str; 6] = ["Meta", "Control", "Alt", "Shift", "Super", "OS"];

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct Shortcut {
    pub key: String,
    pub meta: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl Shortcut {
    pub fn from_value(value: &Value) -> Option<Self> {
        let fields = value.as_object()?;
        let is_on = |name: &str| fields.get(name).and_then(Value::as_bool) == Some(true);
        Some(
            Self {
                key: fields.get("key")?.as_str()?.to_string(),
                meta: is_on("meta"),
                ctrl: is_on("ctrl"),
                alt: is_on("alt"),
                shift: is_on("shift"),
            }
            .normalized(),
        )
    }

    pub fn normalized(&self) -> Self {
        Self {
            key: normalize_shortcut_key(&self.key),
            ..self.clone()
        }
    }

    pub fn signature(&self) -> String {
        let key = normalize_shortcut_key(&self.key);
        [
            (self.meta, "meta"),
            (self.ctrl, "ctrl"),
            (self.alt, "alt"),
            (self.shift, "shift"),
            (!key.is_empty(), key.as_str()),
        ]
        .into_iter()
        .filter_map(|(present, name)| present.then_some(name))
        .collect::<Vec<_>>()
        .join("+")
    }

    pub fn matches(&self, pressed: &Shortcut) -> bool {
        let wanted = self.normalized();
        let key = normalize_shortcut_key(&pressed.key);
        wanted.meta == pressed.meta
            && wanted.ctrl == pressed.ctrl
            && wanted.alt == pressed.alt
            && wanted.shift == pressed.shift
            && (key == wanted.key
                || (wanted.key == "[" && key == "{")
                || (wanted.key == "]" && key == "}"))
    }
}

pub fn normalize_shortcut_key(key: &str) -> String {
    if key == " " {
        return "Space".to_string();
    }
    let trimmed = key.trim();
    let alias = match trimmed.to_lowercase().as_str() {
        "arrowdown" => Some("ArrowDown"),
        "arrowleft" => Some("ArrowLeft"),
        "arrowright" => Some("ArrowRight"),
        "arrowup" => Some("ArrowUp"),
        "esc" => Some("Escape"),
        "return" => Some("Enter"),
        "del" => Some("Delete"),
        _ => None,
    };
    if let Some(alias) = alias {
        return alias.to_string();
    }
    let mut letters = trimmed.chars();
    match (letters.next(), letters.as_str()) {
        (None, _) => String::new(),
        (Some(only), "") => only.to_lowercase().collect(),
        (Some(first), rest) => first.to_uppercase().chain(rest.chars()).collect(),
    }
}

pub fn is_modifier_key(key: &str) -> bool {
    MODIFIER_KEYS.contains(&key)
}

pub fn shortcut_from_key_press(pressed: &Shortcut, code: &str) -> Shortcut {
    let from_code = code
        .strip_prefix("Key")
        .or_else(|| code.strip_prefix("Digit"))
        .filter(|key| !key.is_empty());
    let key = if is_modifier_key(&pressed.key) {
        ""
    } else {
        from_code.unwrap_or(&pressed.key)
    };
    Shortcut {
        key: key.to_string(),
        meta: pressed.meta || pressed.key == "Meta",
        ctrl: pressed.ctrl || pressed.key == "Control",
        alt: pressed.alt || pressed.key == "Alt",
        shift: pressed.shift || pressed.key == "Shift",
    }
    .normalized()
}

pub fn validate_configurable_shortcut(shortcut: &Shortcut) -> Result<(), &'static str> {
    let key = normalize_shortcut_key(&shortcut.key);
    if key.is_empty() {
        return Err("Choose a key.");
    }
    if is_modifier_key(&key) {
        return Err("Choose a non-modifier key.");
    }
    if !(shortcut.meta || shortcut.ctrl || shortcut.alt) {
        return Err("Shortcuts need Cmd, Ctrl, or Alt so normal typing stays safe.");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: &str) -> Shortcut {
        Shortcut {
            key: key.to_string(),
            ..Default::default()
        }
    }

    fn meta(key: &str) -> Shortcut {
        Shortcut {
            meta: true,
            ..press(key)
        }
    }

    #[test]
    fn matches_exact_modifier_combinations() {
        let ctrl_k = Shortcut {
            ctrl: true,
            ..press("k")
        };
        assert!(meta("k").matches(&meta("k")));
        assert!(!ctrl_k.matches(&meta("k")));
    }

    #[test]
    fn matches_keys_case_insensitively() {
        assert!(press("k").matches(&press("K")));
    }

    #[test]
    fn normalizes_shortcut_keys_before_building_signatures() {
        assert_eq!(normalize_shortcut_key(" "), "Space");
        let normalized = Shortcut {
            shift: true,
            ..meta("arrowleft")
        }
        .normalized();
        assert_eq!(normalized.key, "ArrowLeft");
        assert_eq!(normalized.signature(), "meta+shift+ArrowLeft");
    }

    #[test]
    fn rejects_configurable_shortcuts_without_a_safe_modifier() {
        assert_eq!(
            validate_configurable_shortcut(&press("k")),
            Err("Shortcuts need Cmd, Ctrl, or Alt so normal typing stays safe.")
        );
        assert_eq!(
            validate_configurable_shortcut(&meta("Meta")),
            Err("Choose a non-modifier key.")
        );
    }

    #[test]
    fn captures_modifier_only_presses_without_making_them_the_key() {
        assert_eq!(shortcut_from_key_press(&press("Meta"), ""), meta(""));
        assert_eq!(
            shortcut_from_key_press(&press("Alt"), ""),
            Shortcut {
                alt: true,
                ..press("")
            }
        );
        assert_eq!(shortcut_from_key_press(&meta("k"), ""), meta("k"));
        let option_letter = Shortcut {
            alt: true,
            shift: true,
            ..meta("Ô")
        };
        assert_eq!(
            shortcut_from_key_press(&option_letter, "KeyJ"),
            Shortcut {
                key: "j".to_string(),
                ..option_letter.clone()
            }
        );
        assert_eq!(shortcut_from_key_press(&meta(" "), "Space"), meta("Space"));
    }
}

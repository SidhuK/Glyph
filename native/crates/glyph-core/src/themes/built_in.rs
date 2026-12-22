use super::custom::{custom_theme_slug, is_custom_theme_id};

pub const DEFAULT_LIGHT_THEME_ID: &str = "glyph-default";
pub const DEFAULT_DARK_THEME_ID: &str = "glyph-default-dark";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeOption {
    pub id: &'static str,
    pub label: &'static str,
}

const fn option(id: &'static str, label: &'static str) -> ThemeOption {
    ThemeOption { id, label }
}

pub const LIGHT_THEMES: [ThemeOption; 20] = [
    option("glyph-default", "Glyph"),
    option("alucard", "Alucard"),
    option("catppuccin-latte", "Catppuccin Latte"),
    option("dayfox", "Dayfox"),
    option("ef-arbutus", "Arbutus"),
    option("ef-elea-light", "Elea Light"),
    option("everforest-light", "Everforest"),
    option("flexoki-light", "Flexoki Light"),
    option("gruvbox-light", "Gruvbox"),
    option("horizon-light", "Horizon Light"),
    option("kanagawa-lotus", "Kanagawa Lotus"),
    option("melange-light", "Melange Light"),
    option("modus-operandi-tinted", "Modus Operandi Tinted"),
    option("noctis-lilac", "Noctis Lilac"),
    option("papercolor-light", "PaperColor"),
    option("rose-pine-dawn", "Rose Pine Dawn"),
    option("solarized-light", "Solarized Light"),
    option("tokyo-night-day", "Tokyo Night Day"),
    option("ursa", "Ursa"),
    option("zenbones-light", "Zenbones"),
];

pub const DARK_THEMES: [ThemeOption; 22] = [
    option("glyph-default-dark", "Glyph"),
    option("ayu-dark", "Ayu Dark"),
    option("catppuccin-mocha", "Catppuccin Mocha"),
    option("cobalt2", "Cobalt2"),
    option("dracula", "Dracula"),
    option("everforest-dark", "Everforest Dark"),
    option("flexoki-dark", "Flexoki Dark"),
    option("gruvbox-dark", "Gruvbox Dark"),
    option("horizon-dark", "Horizon"),
    option("kanagawa-wave", "Kanagawa Wave"),
    option("melange-dark", "Melange"),
    option("moonfly", "Moonfly"),
    option("nord-dark", "Nord Dark"),
    option("poimandres", "Poimandres"),
    option("rose-pine-moon", "Rose Pine"),
    option("solarized-dark", "Solarized Dark"),
    option("synthwave-84", "SynthWave '84"),
    option("terafox", "Terafox"),
    option("tokyo-night", "Tokyo Night"),
    option("vesper", "Vesper"),
    option("vitesse-dark", "Vitesse Dark"),
    option("zenburn", "Zenburn"),
];

pub fn is_light_theme_id(id: &str) -> bool {
    is_custom_theme_id(id) || LIGHT_THEMES.iter().any(|theme| theme.id == id)
}

pub fn is_dark_theme_id(id: &str) -> bool {
    is_custom_theme_id(id) || DARK_THEMES.iter().any(|theme| theme.id == id)
}

pub fn is_reserved_theme_name(name: &str) -> bool {
    let slug = custom_theme_slug(name);
    let label = name.trim().to_lowercase();
    LIGHT_THEMES
        .iter()
        .chain(&DARK_THEMES)
        .any(|theme| theme.id == slug || theme.label.to_lowercase() == label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guards_shipped_names() {
        assert!(is_reserved_theme_name(" gruvbox "));
        assert!(is_reserved_theme_name("Tokyo Night"));
        assert!(!is_reserved_theme_name("My Theme"));
        assert!(is_light_theme_id("custom:mine"));
        assert!(!is_light_theme_id("dracula"));
        assert!(is_dark_theme_id("dracula"));
    }
}

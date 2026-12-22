use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
pub struct AppCommandManifest {
    pub commands: HashMap<String, ManifestCommand>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ManifestCommand {
    pub id: String,
    pub label: String,
    #[serde(rename = "menuId")]
    pub menu_id: Option<String>,
    #[serde(rename = "defaultBinding")]
    pub default_binding: Option<ManifestShortcut>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ManifestShortcut {
    pub meta: Option<bool>,
    pub ctrl: Option<bool>,
    pub alt: Option<bool>,
    pub shift: Option<bool>,
    pub key: String,
}

static MANIFEST: LazyLock<AppCommandManifest> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../src/shared/appCommandManifest.json"
    ))
    .expect("app command manifest must be valid")
});

static COMMANDS_BY_MENU_ID: LazyLock<HashMap<&'static str, &'static ManifestCommand>> =
    LazyLock::new(|| {
        MANIFEST
            .commands
            .values()
            .filter_map(|command| Some((command.menu_id.as_deref()?, command)))
            .collect()
    });

pub fn command_for_menu_id(menu_id: &str) -> Option<&'static ManifestCommand> {
    COMMANDS_BY_MENU_ID.get(menu_id).copied()
}

pub fn accelerator_for_shortcut(shortcut: &ManifestShortcut) -> String {
    let mut parts = Vec::new();
    if shortcut.meta.unwrap_or(false) {
        parts.push("CmdOrCtrl");
    }
    if shortcut.ctrl.unwrap_or(false) {
        parts.push("Ctrl");
    }
    if shortcut.alt.unwrap_or(false) {
        parts.push("Alt");
    }
    if shortcut.shift.unwrap_or(false) {
        parts.push("Shift");
    }
    parts.push(shortcut.key.as_str());
    parts.join("+")
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::MANIFEST;

    #[test]
    fn menu_ids_are_unique() {
        let menu_ids = MANIFEST
            .commands
            .values()
            .filter_map(|command| command.menu_id.as_deref())
            .collect::<Vec<_>>();
        let unique = menu_ids.iter().copied().collect::<HashSet<_>>();
        assert_eq!(unique.len(), menu_ids.len());
    }
}

use std::collections::HashMap;
use std::fmt;
use std::sync::LazyLock;

use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer};

use super::Shortcut;
use crate::string_enum::string_enum;

string_enum! {
    pub enum CommandCategory {
        Workspace => "workspace",
        Navigation => "navigation",
        Search => "search",
        File => "file",
        Tabs => "tabs",
        Ai => "ai",
        Editor => "editor",
        Settings => "settings",
    }
}

string_enum! {
    pub enum CommandContext {
        Global => "global",
        Space => "space",
        Editor => "editor",
    }
}

pub const SHORTCUT_CATEGORIES: &[CommandCategory] = CommandCategory::ALL;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppCommand {
    pub id: String,
    pub label: String,
    pub description: String,
    pub category: CommandCategory,
    pub context: CommandContext,
    pub default_binding: Option<Shortcut>,
    pub allow_in_editable: bool,
    pub command_palette: bool,
    pub menu_id: Option<String>,
}

impl AppCommand {
    pub fn is_shortcut_configurable(&self) -> bool {
        self.category != CommandCategory::Settings || self.id == "open-settings"
    }
}

#[derive(Deserialize)]
struct Manifest {
    #[serde(deserialize_with = "commands_in_file_order")]
    commands: Vec<(String, AppCommand)>,
}

fn commands_in_file_order<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<(String, AppCommand)>, D::Error> {
    struct InFileOrder;

    impl<'de> Visitor<'de> for InFileOrder {
        type Value = Vec<(String, AppCommand)>;

        fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
            formatter.write_str("a map of commands")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut commands = Vec::new();
            while let Some(entry) = map.next_entry()? {
                commands.push(entry);
            }
            Ok(commands)
        }
    }

    deserializer.deserialize_map(InFileOrder)
}

struct CommandIndex {
    commands: Vec<AppCommand>,
    by_id: HashMap<String, usize>,
    by_menu_id: HashMap<String, usize>,
}

static COMMANDS: LazyLock<CommandIndex> = LazyLock::new(|| {
    let manifest: Manifest = serde_json::from_str(include_str!(
        "../../../../../src/shared/appCommandManifest.json"
    ))
    .expect("app command manifest must be valid");
    let commands: Vec<AppCommand> = manifest
        .commands
        .into_iter()
        .map(|(_, command)| command)
        .collect();
    CommandIndex {
        by_id: commands
            .iter()
            .enumerate()
            .map(|(index, command)| (command.id.clone(), index))
            .collect(),
        by_menu_id: commands
            .iter()
            .enumerate()
            .filter_map(|(index, command)| Some((command.menu_id.clone()?, index)))
            .collect(),
        commands,
    }
});

pub fn command_definitions() -> &'static [AppCommand] {
    &COMMANDS.commands
}

pub fn command_definition(id: &str) -> Option<&'static AppCommand> {
    COMMANDS
        .by_id
        .get(id)
        .map(|index| &COMMANDS.commands[*index])
}

pub fn command_for_menu_id(menu_id: &str) -> Option<&'static AppCommand> {
    COMMANDS
        .by_menu_id
        .get(menu_id)
        .map(|index| &COMMANDS.commands[*index])
}

pub fn shortcut_actions() -> impl Iterator<Item = &'static AppCommand> {
    command_definitions()
        .iter()
        .filter(|command| command.is_shortcut_configurable())
}

pub fn shortcut_action(id: &str) -> Option<&'static AppCommand> {
    command_definition(id).filter(|command| command.is_shortcut_configurable())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    const MENU_COMMAND_IDS: [&str; 28] = [
        "new-note",
        "create-from-template",
        "open-daily-note",
        "open-weekly-note",
        "open-monthly-note",
        "open-quarterly-note",
        "save-note",
        "close-active-tab",
        "open-space",
        "create-space",
        "close-space",
        "reveal-space",
        "open-space-settings",
        "git-sync-now",
        "open-git-sync-settings",
        "open-settings",
        "toggle-ai",
        "ai-attach-current-note",
        "ai-attach-all-open-notes",
        "open-ai-settings",
        "open-shortcuts-settings",
        "open-glyph-website",
        "open-glyph-changelog",
        "open-glyph-privacy",
        "open-glyph-terms",
        "open-glyph-discord",
        "open-glyph-github",
        "open-glyph-x",
    ];

    #[test]
    fn keeps_command_ids_and_embedded_ids_in_sync() {
        let manifest: Manifest = serde_json::from_str(include_str!(
            "../../../../../src/shared/appCommandManifest.json"
        ))
        .unwrap();
        for (id, command) in manifest.commands {
            assert_eq!(id, command.id);
        }
    }

    #[test]
    fn menu_ids_are_unique() {
        let menu_ids: Vec<&str> = command_definitions()
            .iter()
            .filter_map(|command| command.menu_id.as_deref())
            .collect();
        let unique: HashSet<&str> = menu_ids.iter().copied().collect();
        assert_eq!(unique.len(), menu_ids.len());
    }

    #[test]
    fn contains_every_app_handled_menu_command() {
        for id in MENU_COMMAND_IDS {
            assert!(command_definition(id).is_some(), "{id}");
        }
    }
}

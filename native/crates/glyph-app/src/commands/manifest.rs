use gpui::SharedString;

use crate::i18n::translate;

include!(concat!(env!("OUT_DIR"), "/command_table.rs"));

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CommandCategory {
    Workspace,
    Navigation,
    Search,
    File,
    Tabs,
    Ai,
    Editor,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CommandContext {
    Global,
    Space,
    Editor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DefaultShortcut {
    pub meta: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct CommandInfo {
    pub command: Command,
    pub id: &'static str,
    pub category: CommandCategory,
    pub context: CommandContext,
    pub default_shortcut: Option<DefaultShortcut>,
    pub allow_in_editable: bool,
    pub in_palette: bool,
    pub menu_id: Option<&'static str>,
}

impl CommandCategory {
    pub fn label(self) -> SharedString {
        let id = match self {
            Self::Workspace => "workspace",
            Self::Navigation => "navigation",
            Self::Search => "search",
            Self::File => "file",
            Self::Tabs => "tabs",
            Self::Ai => "ai",
            Self::Editor => "editor",
            Self::Settings => "settings",
        };
        translate(&format!("commands:categories.{id}"), None, &[])
    }
}

impl Command {
    pub fn info(self) -> &'static CommandInfo {
        &COMMANDS[self as usize]
    }

    pub fn id(self) -> &'static str {
        self.info().id
    }

    pub fn from_id(id: &str) -> Option<Self> {
        COMMANDS
            .iter()
            .find(|info| info.id == id)
            .map(|info| info.command)
    }

    pub fn label(self) -> SharedString {
        self.text("label")
    }

    pub fn description(self) -> SharedString {
        self.text("description")
    }

    pub fn menu_label(self) -> SharedString {
        self.text("menuLabel")
    }

    pub fn is_shortcut_configurable(self) -> bool {
        self.info().category != CommandCategory::Settings || self == Self::OpenSettings
    }

    fn text(self, field: &str) -> SharedString {
        translate(
            &format!("commands:commands.{}.{field}", self.id()),
            None,
            &[],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_covers_the_shared_manifest() {
        assert_eq!(COMMANDS.len(), 127);
        for info in &COMMANDS {
            assert_eq!(info.command.id(), info.id);
            assert_eq!(Command::from_id(info.id), Some(info.command));
            assert!(!info.command.label().contains("commands."), "{}", info.id);
            if info.menu_id.is_some() {
                let label = info.command.menu_label();
                assert!(!label.contains("commands."), "{}", info.id);
            }
        }
        assert_eq!(
            COMMANDS
                .iter()
                .filter(|info| info.menu_id.is_some())
                .count(),
            74
        );
    }
}

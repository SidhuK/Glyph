use glyph_core::{
    palette::PaletteCommand, rel_path::is_markdown_path, shortcuts::CommandCategory as Category,
    tag_refactor::presentation::TagRefactorAction,
};
use gpui::{App, SharedString, Window};

use crate::{
    assets::IconName,
    commands::{self, Command, CommandCategory},
    i18n::translate,
    shell::{Section, ShellContext, calendar_palette, has_section},
    t,
};

const TAG_PICKER_PREFIX: &str = "tag-refactor-picker:";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum EntryAction {
    Run(Command),
    CopyRelativePath,
    CopyAbsolutePath,
    OpenConnections,
    OpenCalendar,
    RefactorTag(TagRefactorAction, String),
}

#[derive(Clone, Debug)]
pub(super) struct Entry {
    pub item: PaletteCommand,
    pub icon: IconName,
    pub action: EntryAction,
}

impl Entry {
    fn extra(
        id: &str,
        label: SharedString,
        icon: IconName,
        action: EntryAction,
        search_terms: &[&str],
    ) -> Self {
        Self {
            item: PaletteCommand {
                id: id.to_owned(),
                label: label.to_string(),
                search_terms: search_terms.iter().map(ToString::to_string).collect(),
                ..PaletteCommand::default()
            },
            icon,
            action,
        }
    }

    fn command(command: Command, icon: IconName, label: SharedString) -> Self {
        let category = command.info().category;
        Self {
            item: PaletteCommand {
                id: command.id().to_owned(),
                label: label.to_string(),
                category: Some(core_category(category)),
                category_label: category.label().to_string(),
                search_terms: Vec::new(),
            },
            icon,
            action: EntryAction::Run(command),
        }
    }

    pub fn runs(&self) -> Option<Command> {
        match self.action {
            EntryAction::Run(command) => Some(command),
            _ => None,
        }
    }
}

const fn core_category(category: CommandCategory) -> Category {
    match category {
        CommandCategory::Workspace => Category::Workspace,
        CommandCategory::Navigation => Category::Navigation,
        CommandCategory::Search => Category::Search,
        CommandCategory::File => Category::File,
        CommandCategory::Tabs => Category::Tabs,
        CommandCategory::Ai => Category::Ai,
        CommandCategory::Editor => Category::Editor,
        CommandCategory::Settings => Category::Settings,
    }
}

struct Place<'a> {
    context: Option<&'a ShellContext>,
    window: &'a Window,
    cx: &'a App,
}

impl Place<'_> {
    fn open_note(&self) -> Option<String> {
        let path = self.context?.open_path(self.cx)?;
        is_markdown_path(&path).then_some(path)
    }

    fn offers(&self, command: Command) -> bool {
        if !self.suits_settings(command) {
            return false;
        }
        if command.is_enabled(self.window, self.cx) {
            return match (command, self.context) {
                (Command::CloseActiveTab, Some(context)) => {
                    let navigation = context.navigation.read(self.cx);
                    !navigation.tabs().tabs().is_empty()
                }
                _ => true,
            };
        }
        command.runs_in_view(self.cx) && self.open_note().is_some()
    }

    fn suits_settings(&self, command: Command) -> bool {
        let Some(context) = self.context else {
            return true;
        };
        let editor = &context.settings(self.cx).editor;
        let headings = editor.show_collapsible_headings;
        match command {
            Command::CollapseAllHeadings | Command::ExpandAllHeadings => headings,
            Command::ToggleHeadingOrListCollapse => headings || editor.show_collapsible_lists,
            _ => true,
        }
    }

    fn label(&self, command: Command) -> SharedString {
        let Some(context) = self.context else {
            return match command {
                Command::OpenSpace => t!("workspace.openSpace"),
                _ => command.label(),
            };
        };
        match command {
            Command::OpenSpace => t!("workspace.openAnotherSpace"),
            Command::TogglePinActiveTab if self.is_tab_pinned(context) => t!("tabs.unpinTab"),
            Command::TogglePinActiveTab => t!("tabs.pinTab"),
            Command::TogglePinActiveFile if self.is_file_pinned(context) => {
                t!("fileTree.unpinFile")
            }
            Command::TogglePinActiveFile => t!("fileTree.pinFile"),
            _ => command.label(),
        }
    }

    fn is_tab_pinned(&self, context: &ShellContext) -> bool {
        let navigation = context.navigation.read(self.cx);
        navigation
            .tabs()
            .active_tab()
            .is_some_and(|tab| tab.is_pinned)
    }

    fn is_file_pinned(&self, context: &ShellContext) -> bool {
        let path = context.open_path(self.cx);
        path.is_some_and(|path| context.files.read(self.cx).is_pinned(&path))
    }

    fn icon(&self, command: Command, icon: IconName) -> IconName {
        let is_pinned = self.context.is_some_and(|context| match command {
            Command::TogglePinActiveTab => self.is_tab_pinned(context),
            Command::TogglePinActiveFile => self.is_file_pinned(context),
            _ => false,
        });
        if is_pinned {
            IconName::PinOffIcon
        } else {
            icon
        }
    }

    fn extras_after(&self, command: Command) -> Vec<Entry> {
        let Some(context) = self.context else {
            return Vec::new();
        };
        match command {
            Command::CopyNoteMarkdown if context.open_path(self.cx).is_some() => vec![
                Entry::extra(
                    "copy-active-file-relative-path",
                    t!("commandPalette.copyCurrentRelativePath"),
                    IconName::Link01Icon,
                    EntryAction::CopyRelativePath,
                    &["copy file path", "relative path"],
                ),
                Entry::extra(
                    "copy-active-file-absolute-path",
                    t!("commandPalette.copyCurrentAbsolutePath"),
                    IconName::Link01Icon,
                    EntryAction::CopyAbsolutePath,
                    &["copy file path", "absolute path", "full path"],
                ),
            ],
            Command::OpenTasks if has_section(Section::Connections, self.cx) => {
                vec![Entry::extra(
                    "open-connections",
                    t!("commandPalette.openConnections"),
                    IconName::ChartRelationshipIcon,
                    EntryAction::OpenConnections,
                    &[],
                )]
            }
            Command::OpenDatabases if calendar_palette(self.cx).is_some() => vec![Entry::extra(
                "open-calendar",
                t!("commandPalette.openCalendar"),
                IconName::Calendar03Icon,
                EntryAction::OpenCalendar,
                &[],
            )],
            _ => Vec::new(),
        }
    }
}

pub(super) fn entries(context: Option<&ShellContext>, window: &Window, cx: &App) -> Vec<Entry> {
    let place = Place {
        context,
        window,
        cx,
    };
    let has_ai = crate::shell::ShellSettings::get(cx).ai_enabled;
    let mut entries = Vec::new();
    for (command, icon) in super::command_icons::ICONS {
        let is_ai = command.info().category == CommandCategory::Ai
            || command == Command::AiSelectionToContext;
        if (has_ai || !is_ai) && place.offers(command) {
            let (icon, label) = (place.icon(command, icon), place.label(command));
            entries.push(Entry::command(command, icon, label));
        }
        entries.extend(place.extras_after(command));
    }
    entries
}

pub(super) fn tag_entries(
    action: TagRefactorAction,
    context: &ShellContext,
    cx: &App,
) -> Vec<Entry> {
    let category = translate(&format!("shell:tags.refactor.{action}Picker"), None, &[]);
    let tags = context.tags.read(cx).tags().iter();
    tags.map(|tag| Entry {
        item: PaletteCommand {
            id: format!("{TAG_PICKER_PREFIX}{}", tag.tag),
            label: format!("#{}", tag.tag),
            category: None,
            category_label: category.to_string(),
            search_terms: Vec::new(),
        },
        icon: IconName::Tag01Icon,
        action: EntryAction::RefactorTag(action, tag.tag.clone()),
    })
    .collect()
}

pub(super) fn shortcut_keys(command: Command, cx: &App) -> Option<SharedString> {
    let shortcut = commands::shortcut_for(command, cx)?;
    Some(shortcut.parts().concat().into())
}

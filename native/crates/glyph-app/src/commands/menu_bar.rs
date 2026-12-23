use gpui::{
    App, BorrowAppContext as _, Global, Menu, MenuItem, OsAction, SharedString, SystemMenuType,
};
use gpui_component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};

use super::{
    CloseWindow, Command, Hide, HideOthers, Minimize, OpenSpaceAt, Quit, Zoom,
    menu_layout::{self, Entry},
};
use crate::t;

pub const APP_NAME: &str = "Glyph";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentSpace {
    pub path: SharedString,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MenuState {
    pub space_open: bool,
    pub markdown_note_open: bool,
    pub weekly_notes: bool,
    pub monthly_notes: bool,
    pub quarterly_notes: bool,
    pub recent_spaces: Vec<RecentSpace>,
}

impl Global for MenuState {}

pub struct MenuText;

impl MenuText {
    pub const HIDE: &'static str = "Hide Glyph";
    pub const HIDE_OTHERS: &'static str = "Hide Others";
    pub const QUIT: &'static str = "Quit Glyph";
    pub const SERVICES: &'static str = "Services";
    pub const UNDO: &'static str = "Undo";
    pub const REDO: &'static str = "Redo";
    pub const CUT: &'static str = "Cut";
    pub const COPY: &'static str = "Copy";
    pub const PASTE: &'static str = "Paste";
    pub const SELECT_ALL: &'static str = "Select All";
    pub const MINIMIZE: &'static str = "Minimize";
    pub const ZOOM: &'static str = "Zoom";
    pub const CLOSE_WINDOW: &'static str = "Close Window";
}

impl RecentSpace {
    fn label(&self) -> SharedString {
        let trimmed = self.path.trim_end_matches('/');
        match trimmed.rsplit('/').next() {
            Some(name) if !name.is_empty() && name != self.path.as_ref() => {
                format!("{name} — {}", self.path).into()
            }
            _ => self.path.clone(),
        }
    }
}

impl MenuState {
    fn allows(&self, command: Command) -> bool {
        match command {
            Command::CloseSpace | Command::ImportFiles | Command::ImportFolder => self.space_open,
            Command::OpenWeeklyNote => self.space_open && self.weekly_notes,
            Command::OpenMonthlyNote => self.space_open && self.monthly_notes,
            Command::OpenQuarterlyNote => self.space_open && self.quarterly_notes,
            Command::PrintNote | Command::ExportNoteDocx => self.markdown_note_open,
            _ => true,
        }
    }

    fn items(&self, entries: &[Entry]) -> Vec<MenuItem> {
        entries.iter().map(|entry| self.item(entry)).collect()
    }

    fn item(&self, entry: &Entry) -> MenuItem {
        match entry {
            Entry::Separator => MenuItem::separator(),
            Entry::Command(command) => MenuItem::action(command.menu_label(), command.action())
                .disabled(!self.allows(*command)),
            Entry::TextColors => MenuItem::submenu(
                Menu::new(t!("menu:submenus.textColor"))
                    .items(self.items(menu_layout::TEXT_COLORS)),
            ),
            Entry::TextHighlights => MenuItem::submenu(
                Menu::new(t!("menu:submenus.textHighlight"))
                    .items(self.items(menu_layout::TEXT_HIGHLIGHTS)),
            ),
            Entry::RecentSpaces => MenuItem::submenu(
                Menu::new(t!("menu:submenus.recentSpaces")).items(self.recent_items()),
            ),
        }
    }

    fn recent_items(&self) -> Vec<MenuItem> {
        if self.recent_spaces.is_empty() {
            let empty = OpenSpaceAt(SharedString::default());
            return vec![MenuItem::action(t!("menu:recentSpaces.empty"), empty).disabled(true)];
        }
        let spaces = self.recent_spaces.iter();
        spaces
            .map(|space| MenuItem::action(space.label(), OpenSpaceAt(space.path.clone())))
            .collect()
    }

    fn menus(&self) -> Vec<Menu> {
        let mut menus = vec![
            Menu::new(APP_NAME).items(app_items()),
            Menu::new(t!("menu:submenus.file")).items(self.items(menu_layout::FILE)),
            Menu::new(t!("menu:submenus.edit")).items(edit_items()),
        ];
        if self.markdown_note_open {
            let markdown = self.items(menu_layout::MARKDOWN);
            menus.push(Menu::new(t!("menu:submenus.markdown")).items(markdown));
        }
        menus.extend([
            Menu::new(t!("menu:submenus.ai")).items(self.items(menu_layout::AI)),
            Menu::new(t!("menu:submenus.space")).items(self.items(menu_layout::SPACE)),
            Menu::new(t!("menu:submenus.window")).items([
                MenuItem::action(MenuText::MINIMIZE, Minimize),
                MenuItem::action(MenuText::ZOOM, Zoom),
                MenuItem::separator(),
                MenuItem::action(MenuText::CLOSE_WINDOW, CloseWindow),
            ]),
            Menu::new(t!("menu:submenus.help")).items(self.items(menu_layout::HELP)),
        ]);
        menus
    }
}

fn app_items() -> [MenuItem; 9] {
    [
        MenuItem::action(t!("menu:app.about"), Command::OpenAbout.action()),
        MenuItem::action(t!("menu:app.settings"), Command::OpenSettings.action()),
        MenuItem::separator(),
        MenuItem::os_submenu(MenuText::SERVICES, SystemMenuType::Services),
        MenuItem::separator(),
        MenuItem::action(MenuText::HIDE, Hide),
        MenuItem::action(MenuText::HIDE_OTHERS, HideOthers),
        MenuItem::separator(),
        MenuItem::action(MenuText::QUIT, Quit),
    ]
}

fn edit_items() -> [MenuItem; 8] {
    let paste_plain = Command::PasteWithoutFormatting;
    [
        MenuItem::os_action(MenuText::UNDO, Undo, OsAction::Undo),
        MenuItem::os_action(MenuText::REDO, Redo, OsAction::Redo),
        MenuItem::separator(),
        MenuItem::os_action(MenuText::CUT, Cut, OsAction::Cut),
        MenuItem::os_action(MenuText::COPY, Copy, OsAction::Copy),
        MenuItem::os_action(MenuText::PASTE, Paste, OsAction::Paste),
        MenuItem::action(paste_plain.menu_label(), paste_plain.action()),
        MenuItem::os_action(MenuText::SELECT_ALL, SelectAll, OsAction::SelectAll),
    ]
}

pub(super) fn init(cx: &mut App) {
    cx.set_global(MenuState::default());
    rebuild(cx);
}

pub(super) fn rebuild(cx: &mut App) {
    let menus = cx.global::<MenuState>().menus();
    cx.set_menus(menus);
}

pub fn update_menu_state(cx: &mut App, change: impl FnOnce(&mut MenuState)) {
    let changed = cx.update_global(|state: &mut MenuState, _| {
        let before = state.clone();
        change(state);
        *state != before
    });
    if changed {
        rebuild(cx);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::commands::{COMMANDS, RunCommand};

    fn collect(items: &[MenuItem], found: &mut HashSet<Command>) {
        for item in items {
            match item {
                MenuItem::Submenu(menu) => collect(&menu.items, found),
                MenuItem::Action { action, .. } => {
                    if let Some(run) = action.as_any().downcast_ref::<RunCommand>() {
                        found.insert(run.0);
                    }
                }
                MenuItem::Separator | MenuItem::SystemMenu(_) => {}
            }
        }
    }

    #[test]
    fn every_command_with_a_menu_id_is_in_the_menu_bar() {
        let state = MenuState {
            markdown_note_open: true,
            ..MenuState::default()
        };
        let mut found = HashSet::new();
        for menu in state.menus() {
            collect(&menu.items, &mut found);
        }
        let expected = COMMANDS.iter().filter(|info| info.menu_id.is_some());
        let expected: HashSet<Command> = expected.map(|info| info.command).collect();
        assert_eq!(found, expected);
    }

    #[test]
    fn recent_spaces_show_name_and_path() {
        let label = |path: &'static str| RecentSpace { path: path.into() }.label();
        assert_eq!(label("/Users/me/Notes/"), "Notes — /Users/me/Notes/");
        assert_eq!(label("Notes"), "Notes");
    }

    #[test]
    fn the_markdown_menu_needs_an_open_note() {
        assert_eq!(MenuState::default().menus().len(), 7);
        assert!(!MenuState::default().allows(Command::PrintNote));
    }

    fn labels(items: &[MenuItem]) -> Vec<String> {
        let label = |item: &MenuItem| match item {
            MenuItem::Separator => "-".to_owned(),
            MenuItem::Submenu(menu) => format!("{} >", menu.name),
            MenuItem::SystemMenu(menu) => format!("{} >", menu.name),
            MenuItem::Action { name, .. } => name.to_string(),
        };
        items.iter().map(label).collect()
    }

    fn is_disabled(menus: &[Menu], label: &str) -> bool {
        let mut items = menus.iter().flat_map(|menu| &menu.items);
        let found = items.find_map(|item| match item {
            MenuItem::Action { name, disabled, .. } if name == label => Some(*disabled),
            _ => None,
        });
        found.unwrap_or_else(|| panic!("{label} is not in the menu bar"))
    }

    #[test]
    fn the_menu_bar_has_the_system_items_in_order() {
        let state = MenuState {
            markdown_note_open: true,
            ..MenuState::default()
        };
        let menus = state.menus();
        let names: Vec<&str> = menus.iter().map(|menu| menu.name.as_ref()).collect();
        assert_eq!(
            names,
            [
                "Glyph", "File", "Edit", "Markdown", "AI", "Space", "Window", "Help"
            ]
        );
        let app = [
            "About Glyph",
            "Settings…",
            "-",
            "Services >",
            "-",
            "Hide Glyph",
            "Hide Others",
            "-",
            "Quit Glyph",
        ];
        assert_eq!(labels(&menus[0].items), app);
        let edit = [
            "Undo",
            "Redo",
            "-",
            "Cut",
            "Copy",
            "Paste",
            "Paste without Formatting",
            "Select All",
        ];
        assert_eq!(labels(&menus[2].items), edit);
        let window = ["Minimize", "Zoom", "-", "Close Window"];
        assert_eq!(labels(&menus[6].items), window);
    }

    #[test]
    fn items_follow_the_open_space_and_note() {
        let file = |state: &MenuState, command: Command| {
            is_disabled(&state.menus(), &command.menu_label())
        };
        let closed = MenuState::default();
        let open = MenuState {
            space_open: true,
            markdown_note_open: true,
            weekly_notes: true,
            ..MenuState::default()
        };
        for command in [
            Command::ImportFiles,
            Command::CloseSpace,
            Command::OpenWeeklyNote,
            Command::PrintNote,
        ] {
            assert!(file(&closed, command) && !file(&open, command));
        }
        assert!(file(&open, Command::OpenMonthlyNote));
        assert!(!file(&closed, Command::NewNote));
    }
}

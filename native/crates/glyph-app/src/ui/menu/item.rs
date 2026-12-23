use std::rc::Rc;

use gpui::{App, Context, Entity, SharedString, Subscription, Window};

use super::view::MenuView;
use crate::{
    commands::{self, Command},
    ui::Glyph,
};

pub(super) type SelectHandler = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Clone)]
pub enum MenuEntry {
    Item(Box<MenuItem>),
    Label(SharedString),
    Separator,
}

#[derive(Clone)]
pub struct MenuItem {
    pub(super) label: SharedString,
    pub(super) icon: Option<Glyph>,
    pub(super) trailing: Option<SharedString>,
    pub(super) checked: bool,
    pub(super) disabled: bool,
    pub(super) destructive: bool,
    pub(super) stays_open: bool,
    pub(super) hint: Option<SharedString>,
    pub(super) submenu: Option<Menu>,
    pub(super) on_select: Option<SelectHandler>,
}

impl MenuItem {
    pub fn new(
        label: impl Into<SharedString>,
        on_select: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            on_select: Some(Rc::new(on_select)),
            ..Self::inert(label)
        }
    }

    pub fn command(command: Command, cx: &App) -> Self {
        let item = Self::new(command.label(), move |window, cx| {
            window.dispatch_action(Box::new(command.action()), cx)
        });
        match commands::shortcut_for(command, cx) {
            Some(shortcut) => item.trailing(shortcut.label()),
            None => item,
        }
    }

    pub fn labelled(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn submenu(label: impl Into<SharedString>, menu: Menu) -> Self {
        Self {
            submenu: Some(menu),
            ..Self::inert(label)
        }
    }

    fn inert(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            trailing: None,
            checked: false,
            disabled: false,
            destructive: false,
            stays_open: false,
            hint: None,
            submenu: None,
            on_select: None,
        }
    }

    pub fn icon(mut self, icon: impl Into<Glyph>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn trailing(mut self, trailing: impl Into<SharedString>) -> Self {
        self.trailing = Some(trailing.into());
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn stays_open(mut self) -> Self {
        self.stays_open = true;
        self
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }
}

type MenuSource = Rc<dyn Fn(&App) -> Menu>;
type MenuWatch = Rc<dyn Fn(&mut Context<MenuView>) -> Subscription>;

#[derive(Clone)]
pub(super) struct LiveMenu {
    pub(super) build: MenuSource,
    pub(super) watch: MenuWatch,
    pub(super) opened: Rc<dyn Fn(&mut App)>,
}

#[derive(Clone, Default)]
pub struct Menu {
    pub(super) entries: Vec<MenuEntry>,
    pub(super) live: Option<LiveMenu>,
    pub(super) has_quiet_icons: bool,
}

impl Menu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn following<T: 'static>(
        entity: &Entity<T>,
        opened: impl Fn(&mut App) + 'static,
        build: impl Fn(&App) -> Self + 'static,
    ) -> Self {
        let entity = entity.clone();
        Self {
            has_quiet_icons: false,
            entries: Vec::new(),
            live: Some(LiveMenu {
                build: Rc::new(build),
                watch: Rc::new(move |cx| cx.observe(&entity, |menu, _, cx| menu.rebuild(cx))),
                opened: Rc::new(opened),
            }),
        }
    }

    pub fn quiet_icons(mut self) -> Self {
        self.has_quiet_icons = true;
        self
    }

    pub fn item(mut self, item: MenuItem) -> Self {
        self.entries.push(MenuEntry::Item(Box::new(item)));
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = MenuItem>) -> Self {
        self.entries.extend(
            items
                .into_iter()
                .map(|item| MenuEntry::Item(Box::new(item))),
        );
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.entries.push(MenuEntry::Label(label.into()));
        self
    }

    pub fn separator(mut self) -> Self {
        self.entries.push(MenuEntry::Separator);
        self
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(super) fn selectable(&self, index: usize) -> Option<&MenuItem> {
        match self.entries.get(index)? {
            MenuEntry::Item(item) if !item.disabled => Some(item),
            _ => None,
        }
    }

    pub(super) fn checked(&self) -> Option<usize> {
        self.entries
            .iter()
            .position(|entry| matches!(entry, MenuEntry::Item(item) if item.checked))
    }

    pub(super) fn step(&self, from: Option<usize>, forward: bool) -> Option<usize> {
        let count = self.entries.len();
        let start = match (from, forward) {
            (Some(index), true) => index + 1,
            (Some(index), false) => index + count - 1,
            (None, true) => 0,
            (None, false) => count.checked_sub(1)?,
        };
        (0..count)
            .map(|offset| if forward { start + offset } else { start + count - offset } % count)
            .find(|index| self.selectable(*index).is_some())
    }

    pub(super) fn find_prefix(&self, prefix: &str) -> Option<usize> {
        (0..self.entries.len()).find(|index| {
            self.selectable(*index)
                .is_some_and(|item| item.label.to_lowercase().starts_with(prefix))
        })
    }

    #[cfg(test)]
    pub fn choose(&self, label: &str, window: &mut Window, cx: &mut App) {
        let index = self.find_prefix(&label.to_lowercase());
        let item = index.and_then(|index| self.selectable(index));
        let select = item.and_then(|item| item.on_select.clone());
        select.expect("the menu has this item")(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(label: &'static str) -> MenuItem {
        MenuItem::new(label, |_, _| {})
    }

    #[test]
    fn keyboard_steps_skip_labels_and_disabled_items() {
        let menu = Menu::new()
            .label("Sort")
            .item(item("Name"))
            .item(item("Hidden").disabled(true))
            .separator()
            .item(item("Date"));
        assert_eq!(menu.step(None, true), Some(1));
        assert_eq!(menu.step(Some(1), true), Some(4));
        assert_eq!(menu.step(Some(4), true), Some(1));
        assert_eq!(menu.step(Some(1), false), Some(4));
        assert_eq!(menu.step(None, false), Some(4));
        assert_eq!(menu.find_prefix("da"), Some(4));
        assert_eq!(Menu::new().step(None, true), None);
    }
}

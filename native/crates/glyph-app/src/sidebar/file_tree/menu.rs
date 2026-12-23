use std::rc::Rc;

use glyph_core::{
    api::setting_write,
    settings::{FileTreeSortMode, app_settings::FILE_TREE_SORT_MODE},
};
use gpui::{App, SharedString, Window};

use crate::{
    assets::IconName,
    i18n::translate,
    shell::ShellContext,
    t,
    ui::{Menu, MenuItem, report_error},
};

const SORT_MODES: [(FileTreeSortMode, IconName, &str); 6] = [
    (
        FileTreeSortMode::NameAsc,
        IconName::SortingAZ01Icon,
        "nameAsc",
    ),
    (
        FileTreeSortMode::NameDesc,
        IconName::SortingZA01Icon,
        "nameDesc",
    ),
    (
        FileTreeSortMode::ModifiedDesc,
        IconName::ClockArrowDownIcon,
        "modifiedNewest",
    ),
    (
        FileTreeSortMode::ModifiedAsc,
        IconName::ClockArrowUpIcon,
        "modifiedOldest",
    ),
    (
        FileTreeSortMode::CreatedDesc,
        IconName::CalendarArrowDownIcon,
        "createdNewest",
    ),
    (
        FileTreeSortMode::CreatedAsc,
        IconName::CalendarArrowUpIcon,
        "createdOldest",
    ),
];

fn sort_by(context: &ShellContext, mode: FileTreeSortMode, window: &mut Window, cx: &mut App) {
    let saved = context.run(cx, move |core, _| {
        setting_write(core, &FILE_TREE_SORT_MODE, &mode)
    });
    context.finish(saved, window, cx, |_, saved, window, cx| {
        if let Err(error) = saved {
            report_error("Could not update file tree sorting", &error, window, cx);
        }
    });
}

fn mode_label(key: &str) -> SharedString {
    translate(&format!("shell:sort.{key}"), None, &[])
}

pub fn sort_label(current: FileTreeSortMode) -> SharedString {
    let mode = SORT_MODES.iter().find(|(mode, ..)| *mode == current);
    mode.map(|(_, _, key)| mode_label(key)).unwrap_or_default()
}

pub fn sort_choices(
    mut menu: Menu,
    current: FileTreeSortMode,
    choose: impl Fn(FileTreeSortMode, &mut Window, &mut App) + 'static,
) -> Menu {
    let choose = Rc::new(choose);
    for (index, (mode, icon, key)) in SORT_MODES.into_iter().enumerate() {
        if index > 0 && index % 2 == 0 {
            menu = menu.separator();
        }
        let choose = choose.clone();
        menu = menu.item(
            MenuItem::new(mode_label(key), move |window, cx| choose(mode, window, cx))
                .icon(icon)
                .checked(mode == current),
        );
    }
    menu
}

pub fn sort_menu(context: &ShellContext, _: &mut Window, cx: &mut App) -> Menu {
    let current = context.settings(cx).ui.file_tree_sort_mode;
    let sorted = context.clone();
    let menu = Menu::new().quiet_icons().label(t!("sidebar.sort"));
    let menu = sort_choices(menu, current, move |mode, window, cx| {
        sort_by(&sorted, mode, window, cx);
    });
    let (expanded, collapsed) = (context.files.clone(), context.files.clone());
    menu.separator()
        .item(
            MenuItem::new(t!("sidebar.expandAllFolders"), move |_, cx| {
                expanded.update(cx, |files, cx| files.expand_all(cx))
            })
            .icon(IconName::ExpandParagraphIcon),
        )
        .item(
            MenuItem::new(t!("sidebar.collapseAllFolders"), move |_, cx| {
                collapsed.update(cx, |files, cx| files.collapse_all(cx))
            })
            .icon(IconName::ArrowShrinkIcon),
        )
}

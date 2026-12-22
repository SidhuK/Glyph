use glyph_core::{
    api::setting_write,
    settings::{FileTreeSortMode, app_settings::FILE_TREE_SORT_MODE},
};
use gpui::{App, Window};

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

pub fn sort_menu(context: &ShellContext, _: &mut Window, cx: &mut App) -> Menu {
    let current = context.settings(cx).ui.file_tree_sort_mode;
    let mut menu = Menu::new().quiet_icons().label(t!("sidebar.sort"));
    for (index, (mode, icon, key)) in SORT_MODES.into_iter().enumerate() {
        if index > 0 && index % 2 == 0 {
            menu = menu.separator();
        }
        let context = context.clone();
        let label = translate(&format!("shell:sort.{key}"), None, &[]);
        menu = menu.item(
            MenuItem::new(label, move |window, cx| sort_by(&context, mode, window, cx))
                .icon(icon)
                .checked(mode == current),
        );
    }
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

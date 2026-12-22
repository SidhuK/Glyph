use glyph_core::{
    api::FsEntry,
    rel_path::{display_name_from_path, parent_dir},
    text_order::compare_natural,
};
use gpui::{App, Context, IntoElement, SharedString, px};

use super::{PaneArea, trail::Part};
use crate::{
    assets::IconName,
    files::{copy_path_items, file_glyph},
    shell::ShellContext,
    t,
    theme::ActiveTheme as _,
    ui::{DropdownMenu, IconButton, Menu, MenuItem},
};

pub(super) const MENU_WIDTH: f32 = 280.;
const SHOWN_ENTRIES: usize = 200;

fn entry_item(context: &ShellContext, entry: &FsEntry, cx: &App) -> MenuItem {
    if entry.kind == "dir" {
        let menu = folder_menu(context, entry.rel_path.clone().into(), None);
        return MenuItem::submenu(entry.name.clone(), menu).icon(IconName::Folder01Icon);
    }
    let label = if entry.is_markdown {
        display_name_from_path(&entry.name).to_owned()
    } else {
        entry.name.clone()
    };
    let (context, path) = (context.clone(), entry.rel_path.clone());
    let icon = file_glyph(&path, cx.theme()).0;
    MenuItem::new(label, move |_, cx| context.open_file(path.clone(), cx)).icon(icon)
}

pub(super) fn folder_menu(
    context: &ShellContext,
    dir: SharedString,
    title: Option<SharedString>,
) -> Menu {
    let (files, load) = (context.files.clone(), dir.clone());
    let context = context.clone();
    Menu::following(
        &files.clone(),
        move |cx| files.update(cx, |files, cx| files.load(vec![load.to_string()], cx)),
        move |cx| {
            let menu = match &title {
                Some(title) => Menu::new().label(title.clone()),
                None => Menu::new(),
            };
            let Some(entries) = context.files.read(cx).tree().entries(&dir) else {
                return menu.label(t!("breadcrumbs.loading"));
            };
            if entries.is_empty() {
                return menu.label(t!("breadcrumbs.emptyFolder"));
            }
            let mut entries = entries.to_vec();
            entries.sort_by(|left, right| {
                let files_last = (left.kind != "dir").cmp(&(right.kind != "dir"));
                files_last.then_with(|| compare_natural(&left.name, &right.name))
            });
            let shown = entries.iter().take(SHOWN_ENTRIES);
            let menu = menu.items(shown.map(|entry| entry_item(&context, entry, cx)));
            match entries.len().checked_sub(SHOWN_ENTRIES) {
                Some(more) if more > 0 => {
                    menu.label(t!("breadcrumbs.moreItems", count = more as i64))
                }
                _ => menu,
            }
        },
    )
}

impl PaneArea {
    pub(super) fn render_browse(
        &self,
        parent: &Part,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let (context, dir, title) = (
            self.context.clone(),
            parent.path.clone(),
            parent.label.clone(),
        );
        let trigger = IconButton::new(
            SharedString::from(format!("browse-{}", parent.path)),
            IconName::ArrowRight01Icon,
        )
        .size(px(28.))
        .width(px(18.))
        .icon_size(theme.scale.icon.xs)
        .color(theme.colors.text_tertiary)
        .hint(t!("breadcrumbs.browse", name = parent.label));
        DropdownMenu::new(
            SharedString::from(format!("browse-menu-{}", parent.path)),
            trigger,
            move |_, _| folder_menu(&context, dir.clone(), Some(title.clone())),
        )
        .menu_width(px(MENU_WIDTH))
    }
}

pub(super) fn crumb_menu(context: &ShellContext, part: &Part) -> Menu {
    let context = context.clone();
    let (path, is_file) = (part.path.to_string(), part.is_file);
    let reveal = {
        let (context, path) = (context.clone(), path.clone());
        MenuItem::new(t!("breadcrumbs.revealInFileTree"), move |_, cx| {
            if is_file {
                context.show_in_tree(parent_dir(&path), cx);
                context.open_file(path.clone(), cx);
            } else {
                context.show_in_tree(&path, cx);
            }
        })
    };
    let menu = Menu::new()
        .items(copy_path_items(&context, &path))
        .item(reveal);
    if !is_file {
        return menu;
    }
    menu.separator()
        .item(MenuItem::new(t!("fileTree.showInFinder"), move |_, cx| {
            context.reveal_in_finder(&path, cx);
        }))
}

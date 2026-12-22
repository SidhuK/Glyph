use std::rc::Rc;

use glyph_core::rel_path::basename;
use gpui::{AnyElement, Context, FontWeight, IntoElement, Render, Window, div, prelude::*, px};

use super::{
    Creator,
    action::{ActionKind, action},
    folder_menu::FolderMenu,
    folders::{CollectionFolder, busiest_folder},
    tiles::{Layout, layout_tile},
};
use crate::{assets::IconName, t, theme::ActiveTheme as _, ui::Icon};

impl Creator {
    fn render_choice(
        &self,
        folders: &Rc<Vec<CollectionFolder>>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let busy = self.creating.is_some();
        let known = |path: &&String| folders.iter().any(|folder| folder.path == **path);
        let chosen = self.chosen.as_ref().filter(known).map(String::as_str);
        let Some(folder) = chosen.or(busiest_folder(folders)).map(str::to_owned) else {
            let label = t!("collections.creator.newFolder");
            let new_folder = action("new-folder", label, ActionKind::Secondary, busy, cx);
            let theme = cx.theme();
            return div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(theme.scale.text.sm)
                        .text_color(theme.colors.text_secondary)
                        .child(t!("collections.creator.noFolders")),
                )
                .child(new_folder.on_click(
                    cx.listener(|creator, _, window, cx| creator.create_folder(window, cx)),
                ))
                .into_any_element();
        };
        let label = match (busy, self.layout) {
            (true, _) => t!("collections.creator.creating"),
            (false, Layout::Board) => t!("collections.creator.createBoard"),
            (false, Layout::Table) => t!("collections.creator.createTable"),
        };
        let creator = cx.entity();
        let space = self.collections.read(cx).context().space.clone();
        let menu = FolderMenu::new(
            folders.clone(),
            folder.clone(),
            basename(&space).to_owned().into(),
            move |path, cx| {
                creator.update(cx, |creator, cx| {
                    creator.chosen = Some(path);
                    cx.notify();
                });
            },
        );
        let create = action("create-collection", label, ActionKind::Primary, busy, cx);
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(menu)
            .child(create.when(!busy, |create| {
                create.on_click(
                    cx.listener(move |creator, _, _, cx| creator.create(folder.clone(), cx)),
                )
            }))
            .into_any_element()
    }

    fn render_folders(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        match self.folders.clone()? {
            Ok(folders) => Some(self.render_choice(&folders, cx)),
            Err(error) => {
                let theme = cx.theme();
                let note = div()
                    .text_size(theme.scale.text.sm)
                    .text_color(theme.colors.text_secondary)
                    .child(t!("collections.creator.loadFoldersFailed", error = error));
                Some(note.into_any_element())
            }
        }
    }
}

impl Render for Creator {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tiles = [Layout::Board, Layout::Table].map(|layout| {
            let select = cx.listener(move |creator: &mut Self, _, _, cx| {
                creator.layout = layout;
                cx.notify();
            });
            layout_tile(layout, self.layout == layout, cx, select)
        });
        let folders = self.render_folders(cx);
        let busy = self.creating.is_some();
        let cancel = self.collections.read(cx).active().is_some().then(|| {
            let label = t!("collections.creator.cancel");
            let cancel = action("cancel-creator", label, ActionKind::Quiet, busy, cx);
            cancel.mt(px(8.)).on_click(cx.listener(|creator, _, _, cx| {
                creator.collections.update(cx, |collections, cx| {
                    collections.set_error(None, cx);
                    collections.set_creating(false, cx);
                });
            }))
        });
        let theme = cx.theme();
        let (colors, text) = (theme.colors, theme.scale.text);
        div()
            .flex()
            .flex_col()
            .items_center()
            .max_w(px(420.))
            .child(
                Icon::new(IconName::Database01Icon)
                    .size(theme.scale.icon.xl3)
                    .color(colors.text_secondary),
            )
            .child(
                div()
                    .mt(px(12.))
                    .text_size(text.md)
                    .line_height(theme.scale.leading(text.md, 1.25))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text_primary)
                    .child(t!("collections.creator.title")),
            )
            .child(
                div()
                    .mt(px(6.))
                    .max_w(px(380.))
                    .text_center()
                    .text_size(text.sm)
                    .line_height(theme.scale.leading(text.sm, 1.5))
                    .text_color(colors.text_secondary)
                    .child(t!("collections.creator.description")),
            )
            .child(
                div()
                    .flex()
                    .gap(px(12.))
                    .mt(px(24.))
                    .mb(px(20.))
                    .children(tiles),
            )
            .children(folders)
            .children(cancel)
    }
}

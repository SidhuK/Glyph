mod folder_menu;
mod folders;
mod tiles;

use std::rc::Rc;

use glyph_core::{
    api::NewDatabaseView, databases::views::next_collection_name, rel_path::basename,
};
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, IntoElement, Render, SharedString, Subscription,
    Task, Window, div, prelude::*, px,
};

use self::{
    folder_menu::FolderMenu,
    folders::{CollectionFolder, busiest_folder, load_folders},
    tiles::{Layout, layout_tile},
};
use super::state::Collections;
use crate::{
    assets::IconName,
    shell::SpaceEvent,
    t,
    theme::ActiveTheme as _,
    ui::{FocusRing as _, Icon},
};

const CONTROL_HEIGHT: f32 = 32.;

type Folders = Result<Rc<Vec<CollectionFolder>>, SharedString>;

pub struct Creator {
    collections: Entity<Collections>,
    folders: Option<Folders>,
    layout: Layout,
    chosen: Option<String>,
    creating: Option<Task<()>>,
    load: Option<Task<()>>,
    _changes: [Subscription; 2],
}

enum ActionKind {
    Primary,
    Secondary,
    Quiet,
}

fn action(
    id: &'static str,
    label: SharedString,
    kind: ActionKind,
    disabled: bool,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let theme = cx.theme();
    let colors = theme.colors;
    let (fill, hovered, ink, border) = match kind {
        ActionKind::Primary if disabled => {
            let fill = colors.bg_tertiary;
            (fill, fill, colors.text_tertiary, fill)
        }
        ActionKind::Primary => (
            colors.interactive_accent,
            colors.interactive_accent_hover,
            colors.text_inverse,
            gpui::transparent_black(),
        ),
        ActionKind::Secondary => (
            colors.bg_primary,
            colors.bg_hover,
            colors.text_primary,
            colors.border_default,
        ),
        ActionKind::Quiet => (
            gpui::transparent_black(),
            colors.bg_hover,
            colors.text_secondary,
            gpui::transparent_black(),
        ),
    };
    div()
        .id(id)
        .flex()
        .flex_none()
        .h(px(CONTROL_HEIGHT))
        .items_center()
        .px(px(12.))
        .rounded(theme.radius.md)
        .border_1()
        .border_color(border)
        .bg(fill)
        .text_size(theme.scale.text.sm)
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink)
        .when(!disabled, |action| {
            action
                .hover(move |style| style.bg(hovered))
                .tab_index(0)
                .focus_ring(cx)
        })
        .child(label)
}

impl Creator {
    pub fn new(collections: Entity<Collections>, cx: &mut Context<Self>) -> Self {
        let context = collections.read(cx).context().clone();
        let changes = [
            cx.observe(&collections, |_, _, cx| cx.notify()),
            cx.subscribe(&context.changes, |creator, _, event, cx| {
                if matches!(event, SpaceEvent::Changed(_)) {
                    creator.load(cx);
                }
            }),
        ];
        let mut creator = Self {
            collections,
            folders: None,
            layout: Layout::Board,
            chosen: None,
            creating: None,
            load: None,
            _changes: changes,
        };
        creator.load(cx);
        creator
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let context = self.collections.read(cx).context().clone();
        let folders = context.run(cx, load_folders);
        self.load = Some(cx.spawn(async move |creator, cx| {
            let folders = folders.await;
            let shown = creator.update(cx, |creator, cx| {
                creator.folders = Some(folders.map(Rc::new).map_err(SharedString::from));
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the pane closed before its folders were read");
            }
        }));
    }

    fn create(&mut self, folder: String, cx: &mut Context<Self>) {
        let layout = self.layout;
        let task = self.collections.update(cx, |collections, cx| {
            let summaries = collections.summaries().cloned().unwrap_or_default();
            let name = next_collection_name(&summaries, Some(basename(&folder)));
            let view = NewDatabaseView {
                name: layout.label().to_string(),
                layout: layout.id().to_owned(),
            };
            collections.create_database(name, folder, view, cx)
        });
        self.creating = Some(cx.spawn(async move |creator, cx| {
            task.await;
            let finished = creator.update(cx, |creator, cx| {
                creator.creating = None;
                cx.notify();
            });
            if let Err(error) = finished {
                tracing::debug!(%error, "the pane closed before the collection was created");
            }
        }));
        cx.notify();
    }

    fn create_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let context = self.collections.read(cx).context().clone();
        let creator = cx.entity().downgrade();
        context.create_folder_then("", window, cx, move |_, path, _, cx| {
            let chosen = creator.update(cx, |creator, cx| {
                creator.chosen = Some(path);
                creator.load(cx);
            });
            if let Err(error) = chosen {
                tracing::debug!(%error, "the pane closed before the folder was created");
            }
        });
    }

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

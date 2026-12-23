use glyph_core::databases::views::collection_folder_breadcrumbs;
use gpui::{
    Anchor, App, Context, Entity, IntoElement, PromptButton, PromptLevel, Render, SharedString,
    Subscription, Window, div, prelude::*, px,
};

use crate::{
    assets::IconName,
    databases::state::{ActiveView, Collections},
    t,
    theme::ActiveTheme as _,
    ui::{DropdownMenu, Hinted as _, Icon, IconButton, Menu, MenuItem},
};

const CRUMB_WIDTH: f32 = 140.;
const FOLDER_SOURCE: &str = "folder";

pub struct TopBar {
    collections: Entity<Collections>,
    _changes: Subscription,
}

fn folder_crumbs(active: &ActiveView) -> Vec<(String, String)> {
    let source = &active.document.database.source;
    if source.kind != FOLDER_SOURCE {
        return Vec::new();
    }
    let mut crumbs = collection_folder_breadcrumbs(&source.value);
    let name = active.name().trim().to_lowercase();
    let repeats = |(label, _): &(String, String)| label.trim().to_lowercase() == name;
    crumbs.pop_if(|crumb| repeats(crumb));
    crumbs
}

fn collection_menu(collections: &Entity<Collections>, cx: &App) -> Menu {
    let state = collections.read(cx);
    let current = state.active().map(|active| active.database_id());
    let summaries = state.summaries().map(|summaries| summaries.as_slice());
    let mut menu = Menu::new().items(summaries.unwrap_or_default().iter().map(|summary| {
        let (collections, id) = (collections.clone(), summary.id.clone());
        MenuItem::new(summary.name.clone(), move |_, cx| {
            collections.update(cx, |state, cx| state.open_database(&id, cx));
        })
        .icon(IconName::LibraryIcon)
        .checked(current == Some(summary.id.as_str()))
    }));
    if !menu.is_empty() {
        menu = menu.separator();
    }
    let collections = collections.clone();
    menu.item(
        MenuItem::new(t!("collections.newCollection"), move |_, cx| {
            collections.update(cx, |state, cx| state.set_creating(true, cx));
        })
        .icon(IconName::Add),
    )
}

fn confirm_delete(collections: &Entity<Collections>, window: &mut Window, cx: &mut App) {
    let Some(active) = collections.read(cx).active().cloned() else {
        return;
    };
    let question = t!("collections.deleteQuestion", name = active.name());
    let answer = window.prompt(
        PromptLevel::Warning,
        &t!("collections.delete"),
        Some(&question),
        &[
            PromptButton::ok(t!("folio.delete.confirm")),
            PromptButton::cancel(t!("folio.delete.cancel")),
        ],
        cx,
    );
    let collections = collections.downgrade();
    cx.spawn(async move |cx| {
        if answer.await != Ok(0) {
            return;
        }
        let deleted = collections.update(cx, |collections, cx| {
            collections.delete(active.database_id().to_owned(), cx);
        });
        if let Err(error) = deleted {
            tracing::debug!(%error, "the pane closed before the collection was deleted");
        }
    })
    .detach();
}

impl TopBar {
    pub fn new(collections: Entity<Collections>, cx: &mut Context<Self>) -> Self {
        Self {
            _changes: cx.observe(&collections, |_, _, cx| cx.notify()),
            collections,
        }
    }

    fn render_crumbs(&self, active: &ActiveView, cx: &App) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let crumbs = folder_crumbs(active).into_iter().enumerate();
        div()
            .flex()
            .min_w_0()
            .items_center()
            .gap(px(8.))
            .overflow_hidden()
            .text_size(theme.scale.text.sm)
            .text_color(theme.colors.text_tertiary)
            .children(crumbs.map(|(index, (label, path))| {
                div()
                    .flex()
                    .min_w_0()
                    .items_center()
                    .gap(px(8.))
                    .when(index > 0, |crumb| {
                        crumb.child(Icon::new(IconName::ArrowRight).size(theme.scale.icon.xs))
                    })
                    .child(
                        div()
                            .id(SharedString::from(path.clone()))
                            .relative()
                            .min_w_0()
                            .max_w(px(CRUMB_WIDTH))
                            .truncate()
                            .child(label)
                            .hinted(path),
                    )
            }))
    }

    fn render_actions(&self, active: &ActiveView, cx: &App) -> impl IntoElement + use<> {
        let colors = cx.theme().colors;
        let pinned = active.document.database.pinned;
        let (star, color, hint) = match pinned {
            true => (
                IconName::StarFilledIcon,
                colors.text_accent,
                t!("collections.unpin"),
            ),
            false => (
                IconName::StarIcon,
                colors.text_secondary,
                t!("collections.pin"),
            ),
        };
        let (pin, delete) = (self.collections.clone(), self.collections.clone());
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .child(
                IconButton::new("pin-collection", star)
                    .color(color)
                    .hint(hint)
                    .on_click(move |_, _, cx| {
                        pin.update(cx, |state, cx| state.set_pinned(!pinned, cx));
                    }),
            )
            .child(
                DropdownMenu::new(
                    "collection-options",
                    IconButton::new("collection-options-trigger", IconName::MoreHorizontalIcon)
                        .hint(t!("collections.options")),
                    move |_, _| {
                        let collections = delete.clone();
                        Menu::new().item(
                            MenuItem::new(t!("collections.delete"), move |window, cx| {
                                confirm_delete(&collections, window, cx);
                            })
                            .icon(IconName::Delete)
                            .destructive(),
                        )
                    },
                )
                .anchor(Anchor::TopRight),
            )
    }
}

impl Render for TopBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.collections.read(cx).active().cloned();
        let hint = match active {
            Some(_) => t!("collections.switch"),
            None => t!("collections.select"),
        };
        let collections = self.collections.clone();
        div()
            .flex()
            .w_full()
            .min_w_0()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(4.))
                    .ml(px(-6.))
                    .child(DropdownMenu::new(
                        "switch-collection",
                        IconButton::new("switch-collection-trigger", IconName::Database01Icon)
                            .hint(hint),
                        move |_, cx| collection_menu(&collections, cx),
                    ))
                    .children(active.as_ref().map(|active| self.render_crumbs(active, cx))),
            )
            .children(
                active
                    .as_ref()
                    .map(|active| self.render_actions(active, cx)),
            )
    }
}

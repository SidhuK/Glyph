use std::rc::Rc;

use glyph_core::api::DatabaseViewDefinition;
use gpui::{Context, Entity};

use super::{
    view_names::{next_view_name, view_after_deleting},
    view_tabs::{BOARD, TABLE, ViewTabs},
};
use crate::{
    assets::IconName,
    databases::state::{ActiveView, Collections},
    t,
    ui::{Menu, MenuItem},
};

impl ViewTabs {
    pub(super) fn rename(&self, view: String, name: String, cx: &mut Context<Self>) {
        if name.is_empty() {
            return;
        }
        self.collections.update(cx, |collections, cx| {
            collections.change(
                move |database| {
                    if let Some(view) = database.view_mut(&view) {
                        view.name.clone_from(&name);
                    }
                },
                cx,
            );
        });
    }

    pub(super) fn select(&self, view: &str, cx: &mut Context<Self>) {
        self.collections
            .update(cx, |collections, cx| collections.select_view(view, cx));
    }

    pub(super) fn add_view(&self, cx: &mut Context<Self>) {
        self.collections.update(cx, |collections, cx| {
            let Some(active) = collections.active().cloned() else {
                return;
            };
            let views = &active.document.database.views;
            let name = next_view_name(views, &views[0].layout);
            let view = DatabaseViewDefinition::from_template(&name, &views[0]);
            let id = view.id.clone();
            collections.change(
                move |database| {
                    if database.view_mut(&view.id).is_none() {
                        database.views.push(view.clone());
                    }
                },
                cx,
            );
            collections.select_view(&id, cx);
        });
    }

    fn delete_view(collections: &Entity<Collections>, cx: &mut gpui::App) {
        collections.update(cx, |collections, cx| {
            let Some(active) = collections.active().cloned() else {
                return;
            };
            let deleted = active.view.id.clone();
            let views = &active.document.database.views;
            let Some(next) = view_after_deleting(views, &deleted) else {
                return;
            };
            collections.change(
                move |database| database.views.retain(|view| view.id != deleted),
                cx,
            );
            collections.select_view(&next, cx);
        });
    }

    pub(super) fn view_menu(&self, active: &Rc<ActiveView>, cx: &mut Context<Self>) -> Menu {
        let layout = |label, icon, layout: &'static str| {
            let collections = self.collections.clone();
            MenuItem::new(label, move |_, cx| {
                collections.update(cx, |collections, cx| {
                    collections.change_view(move |view| view.layout = layout.to_owned(), cx);
                });
            })
            .icon(icon)
            .checked(active.view.layout == layout)
        };
        let (tabs, view) = (cx.entity().downgrade(), active.view.id.clone());
        let collections = self.collections.clone();
        Menu::new()
            .label(t!("collections.viewMenu.viewType"))
            .item(layout(
                t!("collections.viewMenu.table"),
                IconName::TableIcon,
                TABLE,
            ))
            .item(layout(
                t!("collections.viewMenu.board"),
                IconName::LayoutThreeColumnIcon,
                BOARD,
            ))
            .separator()
            .item(
                MenuItem::new(t!("collections.viewMenu.rename"), move |window, cx| {
                    let started = tabs.update(cx, |tabs, cx| tabs.start_rename(&view, window, cx));
                    if let Err(error) = started {
                        tracing::debug!(%error, "the pane closed before the view was renamed");
                    }
                })
                .icon(IconName::Edit),
            )
            .separator()
            .item(
                MenuItem::new(t!("collections.viewMenu.deleteView"), move |_, cx| {
                    Self::delete_view(&collections, cx);
                })
                .icon(IconName::Delete)
                .destructive()
                .disabled(active.document.database.views.len() < 2),
            )
    }
}

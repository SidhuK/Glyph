use std::rc::Rc;

use glyph_core::api::{ROW_PAGE_SIZE, databases_query_rows};
use gpui::Context;

use super::{
    ActiveView, Collections,
    reading::{Loaded, Wanted},
};
use crate::{app::update_interface_state, careful::unexpected_problem};

impl Collections {
    pub fn open_database(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.database.as_deref() != Some(id) {
            self.view = None;
        }
        self.database = Some(id.to_owned());
        self.is_creating = false;
        self.reload(cx);
        cx.notify();
    }

    pub fn select_view(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.view.as_deref() == Some(id) {
            return;
        }
        self.view = Some(id.to_owned());
        self.reload(cx);
        cx.notify();
    }

    fn is_showing_wanted(&self) -> bool {
        self.active.as_ref().is_some_and(|active| {
            Some(active.database_id()) == self.database.as_deref()
                && Some(&active.view.id) == self.view.as_ref()
        })
    }

    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        self.is_stale = false;
        let loaded = match self.is_showing_wanted() {
            true => self.rows.items().len() as u32,
            false => 0,
        };
        let wanted = Wanted {
            database: self.database.clone(),
            view: self.view.clone(),
            rows: loaded.max(ROW_PAGE_SIZE),
        };
        self.more = None;
        let loaded = self
            .writer
            .read(move |core, window| Loaded::read(core, window, wanted));
        self.load = Some(cx.spawn(async move |collections, cx| {
            let loaded = loaded.await.unwrap_or_else(|_| Err(unexpected_problem()));
            let shown = collections.update(cx, |collections, cx| {
                collections.load = None;
                match loaded {
                    Ok(loaded) => collections.show(loaded, cx),
                    Err(error) => collections.set_error(Some(error.into()), cx),
                }
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the collection closed before it was read");
            }
        }));
    }

    fn show(&mut self, loaded: Loaded, cx: &mut Context<Self>) {
        self.summaries = Some(Rc::new(loaded.summaries));
        self.status_colors = Rc::new(loaded.status_colors);
        let previous = self.active.clone();
        let Some(shown) = loaded.shown else {
            self.leave_document();
            self.database = None;
            self.view = None;
            self.active = None;
            update_interface_state(cx, |state| state.selected_database_id = None);
            return cx.notify();
        };
        let id = shown.document.database.id.clone();
        if self.database_shown() != Some(&id) {
            self.leave_document();
        }
        if self.pending.is_empty() {
            self.document = Some(shown.document);
        }
        self.rows.replace(shown.rows);
        self.database = Some(id);
        let active = self.build(&shown.view);
        self.view = Some(shown.view);
        self.activate(active);
        let changed = match (&previous, &self.active) {
            (Some(previous), Some(active)) => {
                previous.view.id != active.view.id || previous.database_id() != active.database_id()
            }
            _ => true,
        };
        if changed {
            self.selected_row = None;
            self.lane_error = None;
            self.error = None;
            self.remember_selection(cx);
        }
        cx.notify();
    }

    pub(super) fn database_shown(&self) -> Option<&String> {
        self.document.as_ref().map(|shown| &shown.database.id)
    }

    fn leave_document(&mut self) {
        self.epoch += 1;
        self.pending.clear();
        self.document = None;
    }

    fn remember_selection(&self, cx: &Context<Self>) {
        let (Some(database), Some(view)) = (self.database.clone(), self.view.clone()) else {
            return;
        };
        update_interface_state(cx, move |state| {
            state.select_view(&database, Some(&view));
            state.selected_database_id = Some(database);
        });
    }

    pub(super) fn rebuild(&mut self) {
        let shown = self.active.as_ref().map(|active| active.view.id.clone());
        if let Some(view) = shown.or_else(|| self.view.clone()) {
            let active = self.build(&view);
            self.activate(active);
        }
    }

    fn build(&self, view: &str) -> Option<ActiveView> {
        let mut document = self.document.clone()?;
        for change in &self.pending {
            change(&mut document.database);
        }
        let known = document.database.views.iter().any(|known| known.id == view);
        let view = match known {
            true => view.to_owned(),
            false => document.database.views.first()?.id.clone(),
        };
        ActiveView::of(document, &view)
    }

    fn activate(&mut self, active: Option<ActiveView>) {
        if self.active.as_deref() != active.as_ref() {
            self.active = active.map(Rc::new);
        }
    }

    pub fn load_more(&mut self, cx: &mut Context<Self>) {
        let (Some(offset), Some(active)) = (self.rows.next_offset(), self.active.clone()) else {
            return;
        };
        if self.more.is_some() || self.is_loading() {
            return;
        }
        let (database, view) = (active.database_id().to_owned(), active.view.id.clone());
        let page = self.writer.read(move |core, window| {
            databases_query_rows(core, window, database, view, Some(offset), None)
        });
        self.more = Some(cx.spawn(async move |collections, cx| {
            let page = page.await.unwrap_or_else(|_| Err(unexpected_problem()));
            let shown = collections.update(cx, |collections, cx| {
                collections.more = None;
                match page {
                    Ok(page) => collections.rows.append(page),
                    Err(error) => {
                        collections.rows.end();
                        collections.error = Some(error.into());
                    }
                }
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the collection closed before more notes were read");
            }
        }));
        cx.notify();
    }
}

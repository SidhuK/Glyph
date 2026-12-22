use std::{collections::BTreeMap, rc::Rc, time::Duration};

use glyph_core::{
    Core,
    api::{
        DatabaseDocument, DatabaseQueryResult, DatabaseSource, DatabaseSummary, ROW_PAGE_SIZE,
        databases_get, databases_list, databases_query_rows, databases_status_colors_get,
        interface_state_load,
    },
    databases::views::{collection_folder_path, selected_database_id, selected_view_id},
    rel_path::parent_dir,
    space_changes::SpaceRefresh,
};
use gpui::Context;

use super::{ActiveView, Collections, signal::CollectionChanged};
use crate::app::update_interface_state;

const REFRESH_DELAY: Duration = Duration::from_millis(200);
const FOLDER_SOURCE: &str = "folder";

struct Wanted {
    database: Option<String>,
    view: Option<String>,
    rows: u32,
}

struct Loaded {
    summaries: Vec<DatabaseSummary>,
    status_colors: BTreeMap<String, String>,
    shown: Option<Shown>,
}

struct Shown {
    document: DatabaseDocument,
    view: String,
    rows: DatabaseQueryResult,
}

impl Loaded {
    fn read(core: &Core, window: &str, wanted: Wanted) -> Result<Self, String> {
        let summaries = databases_list(core, window)?;
        let status_colors = databases_status_colors_get(core, window)?;
        let remembered = interface_state_load(core).unwrap_or_else(|error| {
            tracing::error!(%error, "could not read the last opened collection");
            Default::default()
        });
        let database = selected_database_id(
            &summaries,
            wanted.database.as_deref(),
            None,
            remembered.selected_database_id.as_deref(),
        );
        let shown = match database {
            Some(id) => {
                let document = databases_get(core, window, id.to_owned())?;
                let last = remembered.selected_view_ids.get(id).map(String::as_str);
                let view = selected_view_id(&document.database.views, wanted.view.as_deref(), last)
                    .ok_or("the collection has no views")?
                    .to_owned();
                let rows = databases_query_rows(
                    core,
                    window,
                    id.to_owned(),
                    view.clone(),
                    None,
                    Some(wanted.rows),
                )?;
                Some(Shown {
                    document,
                    view,
                    rows,
                })
            }
            None => None,
        };
        Ok(Self {
            summaries,
            status_colors,
            shown,
        })
    }
}

fn touches_folder(path: &str, source: &DatabaseSource) -> bool {
    let folder = collection_folder_path(&source.value);
    if folder.is_empty() || path == folder || folder.starts_with(&format!("{path}/")) {
        return true;
    }
    let inside = path.starts_with(&format!("{folder}/"));
    inside && (source.recursive || parent_dir(path) == folder)
}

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
            let Ok(loaded) = loaded.await else {
                return;
            };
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
            let Ok(page) = page.await else {
                return;
            };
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

    pub(super) fn is_changed_by(&self, refresh: &SpaceRefresh) -> bool {
        let Some(active) = &self.active else {
            return refresh.reload_all;
        };
        let source = &active.document.database.source;
        refresh.reload_all
            || source.kind != FOLDER_SOURCE
            || refresh
                .written
                .iter()
                .chain(&refresh.removed)
                .any(|path| touches_folder(path, source))
    }

    pub(super) fn follow_other(&mut self, change: &CollectionChanged, cx: &mut Context<Self>) {
        if change.space == self.context.space && change.source != cx.entity_id() {
            self.refresh_soon(cx);
        }
    }

    pub(super) fn refresh_soon(&mut self, cx: &mut Context<Self>) {
        self.refresh = Some(cx.spawn(async move |collections, cx| {
            cx.background_executor().timer(REFRESH_DELAY).await;
            let marked = collections.update(cx, |collections, cx| {
                collections.is_stale = true;
                cx.notify();
            });
            if let Err(error) = marked {
                tracing::debug!(%error, "the collection closed before it was refreshed");
            }
        }));
    }

    pub fn refresh_if_stale(&mut self, cx: &mut Context<Self>) {
        if self.is_stale {
            self.reload(cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_collection_follows_only_its_own_notes() {
        let source = |recursive| DatabaseSource {
            kind: FOLDER_SOURCE.to_owned(),
            value: "Work/Plans".to_owned(),
            recursive,
        };
        assert!(touches_folder("Work/Plans/a.md", &source(false)));
        assert!(touches_folder("Work", &source(false)));
        assert!(!touches_folder("Work/Plans/Old/a.md", &source(false)));
        assert!(touches_folder("Work/Plans/Old/a.md", &source(true)));
        assert!(!touches_folder("Work/Plans 2/a.md", &source(true)));
    }
}

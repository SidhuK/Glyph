use std::sync::Arc;

use glyph_core::api::{
    DatabaseDefinition, DatabaseDocument, DatabaseViewDefinition, databases_change,
    databases_delete, databases_list, databases_set_pinned,
};
use gpui::{Context, SharedString};

use super::{
    ActiveView, Collections,
    signal::{CollectionChanged, CollectionSignal},
};
use crate::careful::unexpected_problem;

pub(super) type Change = Arc<dyn Fn(&mut DatabaseDefinition) + Send + Sync>;

const STOPPED: &str = "the collection could not be saved";

impl Collections {
    pub fn change(
        &mut self,
        change: impl Fn(&mut DatabaseDefinition) + Send + Sync + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.database_shown().cloned() else {
            return;
        };
        let before = self.active.clone();
        let change: Change = Arc::new(change);
        self.pending.push_back(change.clone());
        self.rebuild();
        if before == self.active {
            self.pending.pop_back();
            return;
        }
        let saved = self
            .writer
            .run(move |core, window| databases_change(core, window, &id, |next| change(next)));
        let epoch = self.epoch;
        cx.spawn(async move |collections, cx| {
            let saved = saved.await.unwrap_or_else(|_| Err(STOPPED.to_owned()));
            let shown = collections.update(cx, |collections, cx| {
                collections.finish_change(epoch, saved, cx);
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the collection closed before its change was saved");
            }
        })
        .detach();
        cx.notify();
    }

    pub fn change_view(
        &mut self,
        change: impl Fn(&mut DatabaseViewDefinition) + Send + Sync + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.active.as_ref().map(|active| active.view.id.clone()) else {
            return;
        };
        self.change(
            move |database| {
                if let Some(view) = database.view_mut(&id) {
                    change(view);
                }
            },
            cx,
        );
    }

    fn finish_change(
        &mut self,
        epoch: usize,
        saved: Result<DatabaseDocument, String>,
        cx: &mut Context<Self>,
    ) {
        if saved.is_ok() {
            self.announce(cx);
        }
        if self.epoch != epoch {
            if saved.is_ok() {
                self.reload_summaries(cx);
            }
            return;
        }
        self.pending.pop_front();
        match saved {
            Ok(saved) => self.adopt(saved, cx),
            Err(error) => {
                self.error = Some(error.into());
                self.rebuild();
                self.reload(cx);
            }
        }
        cx.notify();
    }

    fn adopt(&mut self, saved: DatabaseDocument, cx: &mut Context<Self>) {
        let view = self.active.as_ref().map(|active| active.view.id.clone());
        let loaded = self
            .document
            .replace(saved)
            .zip(view)
            .and_then(|(document, view)| ActiveView::of(document, &view));
        self.error = None;
        self.rebuild();
        let (Some(loaded), Some(active)) = (loaded, self.active.clone()) else {
            return self.reload(cx);
        };
        if !active.queries_like(&loaded) {
            self.reload(cx);
        }
        let (next, previous) = (&active.document.database, &loaded.document.database);
        if next.changes_summary_of(previous) {
            self.reload_summaries(cx);
        }
    }

    pub(super) fn reload_summaries(&mut self, cx: &mut Context<Self>) {
        let listed = self.writer.run(databases_list);
        cx.spawn(async move |collections, cx| {
            let listed = listed.await.unwrap_or_else(|_| Err(unexpected_problem()));
            let shown = collections.update(cx, |collections, cx| {
                match listed {
                    Ok(summaries) => collections.summaries = Some(summaries.into()),
                    Err(error) => collections.error = Some(error.into()),
                }
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the collection closed before the list was read");
            }
        })
        .detach();
    }

    pub(super) fn announce(&self, cx: &mut Context<Self>) {
        let change = CollectionChanged {
            source: cx.entity_id(),
            space: self.context.space.clone(),
        };
        CollectionSignal::global(cx).update(cx, |_, cx| cx.emit(change));
    }

    pub fn rename(&mut self, name: &str, cx: &mut Context<Self>) {
        let name = name.trim().to_owned();
        if !name.is_empty() {
            self.change(move |database| database.name.clone_from(&name), cx);
        }
    }

    pub fn set_pinned(&mut self, pinned: bool, cx: &mut Context<Self>) {
        let Some(id) = self.database_shown().cloned() else {
            return;
        };
        let saved = self
            .writer
            .run(move |core, window| databases_set_pinned(core, window, id, pinned));
        self.reload_after(saved, cx);
    }

    pub fn delete(&mut self, id: String, cx: &mut Context<Self>) {
        let deleted = self
            .writer
            .run(move |core, window| databases_delete(core, window, id));
        self.reload_after(deleted, cx);
    }

    fn reload_after<T: 'static>(
        &mut self,
        written: futures::channel::oneshot::Receiver<Result<T, String>>,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |collections, cx| {
            let written = written.await.unwrap_or_else(|_| Err(STOPPED.to_owned()));
            let shown = collections.update(cx, |collections, cx| match written {
                Ok(_) => {
                    collections.announce(cx);
                    collections.error = None;
                    collections.reload(cx);
                }
                Err(error) => collections.set_error(Some(SharedString::from(error)), cx),
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the collection closed before its change was saved");
            }
        })
        .detach();
    }
}

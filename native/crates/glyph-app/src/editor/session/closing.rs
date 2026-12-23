use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError, Weak},
    thread::{JoinHandle, spawn},
};

use glyph_core::diagnostics::lock_soon;
use gpui::{App, Global, SharedString};

use super::{
    crash::{self, unlocked},
    draft::Draft,
    last_edits::LastEdits,
};
use crate::editor::host::SharedHost;

type Writing = Arc<Mutex<Option<JoinHandle<()>>>>;
type Left = Vec<(SharedHost, LastEdits)>;

#[derive(Default)]
struct Held {
    drafts: Mutex<Vec<Weak<Draft>>>,
    left: Mutex<Left>,
    pending: Mutex<Vec<(SharedString, Writing)>>,
    retrying: Mutex<()>,
}

#[derive(Clone, Default)]
pub struct Unwritten(Arc<Held>);

impl Global for Unwritten {}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn is_running(writing: &Writing) -> bool {
    writing.try_lock().map_or(true, |handle| {
        handle.as_ref().is_some_and(|handle| !handle.is_finished())
    })
}

fn forget(left: &mut Left, id: &SharedString, edits: &LastEdits) {
    left.retain(|(host, kept)| host.id() != *id || kept.text != edits.text);
}

impl Unwritten {
    pub fn of(cx: &mut App) -> Self {
        cx.default_global::<Self>().clone()
    }

    pub(super) fn new_draft(&self) -> Arc<Draft> {
        let draft = Arc::new(Draft::default());
        let mut drafts = lock(&self.0.drafts);
        drafts.retain(|draft| draft.strong_count() > 0);
        drafts.push(Arc::downgrade(&draft));
        draft
    }

    fn join(&self, wanted: impl Fn(&SharedString) -> bool) {
        let pending = lock(&self.0.pending);
        let awaited = pending.iter().filter(|(id, _)| wanted(id)).cloned();
        let awaited: Vec<_> = awaited.collect();
        drop(pending);
        for (note, writing) in awaited {
            let handle = lock(&writing).take();
            if handle.is_some_and(|handle| handle.join().is_err()) {
                tracing::error!(%note, "a note could not be saved while it closed");
            }
        }
    }

    fn hold(&self, host: &SharedHost, edits: &LastEdits) {
        lock(&self.0.left).push((host.clone(), edits.clone()));
    }

    fn write_held(&self, host: &SharedHost, edits: &LastEdits) {
        if edits.keep(host).is_on_disk() {
            self.let_go(&host.id(), edits);
        }
    }

    pub(super) fn write(&self, host: &SharedHost, edits: &LastEdits) {
        self.hold(host, edits);
        self.write_held(host, edits);
    }

    pub(super) fn write_in_background(&self, host: SharedHost, edits: LastEdits) {
        self.hold(&host, &edits);
        let (id, unwritten) = (host.id(), self.clone());
        let handle = spawn(move || unwritten.write_held(&host, &edits));
        let mut pending = lock(&self.0.pending);
        pending.retain(|(_, writing)| is_running(writing));
        pending.push((id, Arc::new(Mutex::new(Some(handle)))));
    }

    pub fn left_by(&self, id: &SharedString) -> Option<LastEdits> {
        self.join(|pending| pending == id);
        let left = lock(&self.0.left);
        let newest = left.iter().rev().find(|(host, _)| host.id() == *id);
        newest.map(|(_, edits)| edits.clone())
    }

    pub(super) fn let_go(&self, id: &SharedString, edits: &LastEdits) {
        forget(&mut lock(&self.0.left), id, edits);
    }

    pub fn finish(&self) {
        self.finish_notes(|_| true);
    }

    pub(super) fn finish_note(&self, id: &SharedString) {
        self.finish_notes(|note| note == id);
    }

    fn finish_notes(&self, wanted: impl Fn(&SharedString) -> bool) {
        self.join(&wanted);
        let _retrying = lock(&self.0.retrying);
        let left = lock(&self.0.left).clone();
        for (host, edits) in left {
            if wanted(&host.id()) {
                self.write_held(&host, &edits);
            }
        }
    }

    pub(super) fn rescue(&self) {
        let drafts = lock_soon(&self.0.drafts).map(|drafts| drafts.clone());
        for draft in drafts.iter().flatten().filter_map(|draft| draft.upgrade()) {
            crash::attempt(|| draft.rescue());
        }
        let _retrying = lock_soon(&self.0.retrying);
        let left = lock_soon(&self.0.left).map(|left| left.clone());
        for (host, edits) in left.iter().flatten() {
            crash::attempt(|| {
                if edits.keep(&unlocked(host)).is_on_disk()
                    && let Some(mut left) = lock_soon(&self.0.left)
                {
                    forget(&mut left, &host.id(), edits);
                }
            });
        }
    }
}

pub fn init(cx: &mut App) {
    let unwritten = Unwritten::of(cx);
    crash::rescue_when_it_happens(unwritten.clone());
    cx.on_app_quit(move |_| {
        unwritten.finish();
        async {}
    })
    .detach();
}

use std::rc::Rc;

use glyph_core::{CoreEvent, rel_path::is_markdown_path, space_changes::SpaceRefresh};
use gpui::{Context, Entity, SharedString, Subscription, Task};

use super::{
    reading::{NoteItems, NoteQuery},
    status_colors::StatusColors,
};
use crate::{
    app::core_events,
    shell::{SpaceAccess, SpaceChanges, SpaceEvent},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reading {
    Items,
    More,
}

pub struct NoteList {
    access: SpaceAccess,
    query: Option<NoteQuery>,
    items: Option<Rc<NoteItems>>,
    error: Option<SharedString>,
    reading: Option<(Reading, Task<()>)>,
    is_stale: bool,
    keeps_files: bool,
    _changes: [Subscription; 2],
}

fn changes_files(refresh: &SpaceRefresh) -> bool {
    let mut changed = refresh.written.iter().chain(&refresh.removed);
    refresh.reload_all
        || !refresh.path_changes.is_empty()
        || changed.any(|path| !is_markdown_path(path))
}

impl NoteList {
    pub fn new(
        access: SpaceAccess,
        changes: &Entity<SpaceChanges>,
        cx: &mut Context<Self>,
    ) -> Self {
        let space_changes = cx.subscribe(changes, |list, _, event, cx| match event {
            SpaceEvent::Changed(refresh) => {
                list.keeps_files &= !changes_files(refresh);
                list.reload(cx);
            }
            SpaceEvent::Indexed => list.reload(cx),
        });
        let recolored = cx.subscribe(&core_events(cx), |list, _, envelope, cx| {
            if let CoreEvent::StatusColorsChanged { space, colors } = &envelope.event
                && *space == *list.access.space
            {
                list.recolor(StatusColors(colors.clone()), cx);
            }
        });
        Self {
            access,
            query: None,
            items: None,
            error: None,
            reading: None,
            is_stale: false,
            keeps_files: true,
            _changes: [space_changes, recolored],
        }
    }

    pub fn items(&self) -> Option<&Rc<NoteItems>> {
        self.items.as_ref()
    }

    pub fn error(&self) -> Option<&SharedString> {
        self.error.as_ref()
    }

    pub fn is_reading_more(&self) -> bool {
        matches!(self.reading, Some((Reading::More, _)))
    }

    pub fn is_settled(&self) -> bool {
        self.reading.is_none()
    }

    pub fn show(&mut self, query: NoteQuery, cx: &mut Context<Self>) {
        if self.query.as_ref() == Some(&query) {
            return;
        }
        let same_scope = self
            .items
            .as_ref()
            .is_some_and(|items| items.query.notes.scope == query.notes.scope);
        if !same_scope {
            self.items = None;
        }
        self.query = Some(query);
        self.read(1, cx);
    }

    fn recolor(&mut self, colors: StatusColors, cx: &mut Context<Self>) {
        self.is_stale |= self.reading.is_some();
        if let Some(items) = &mut self.items {
            Rc::make_mut(items).status_colors = colors;
            cx.notify();
        }
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        if self.query.is_none() {
            return;
        }
        if self.reading.is_some() {
            self.is_stale = true;
            return;
        }
        let pages = self.items.as_ref().map_or(1, |items| items.pages());
        self.read(pages, cx);
    }

    fn read(&mut self, pages: usize, cx: &mut Context<Self>) {
        let Some(query) = self.query.clone() else {
            return;
        };
        let known = self.items.as_ref().filter(|items| {
            self.keeps_files && self.error.is_none() && items.query.has_same_files(&query)
        });
        let files = known.map(|items| items.files.clone());
        self.is_stale = false;
        let read = self.access.run(cx, move |core, window| {
            NoteItems::read(core, window, query, pages, files)
        });
        self.settle(Reading::Items, read, cx);
    }

    pub fn read_more(&mut self, cx: &mut Context<Self>) {
        let Some(items) = self.items.as_ref().filter(|items| items.has_more()) else {
            return;
        };
        if self.reading.is_some() {
            return;
        }
        let items = NoteItems::clone(items);
        let read = self
            .access
            .run(cx, move |core, window| items.read_more(core, window));
        self.settle(Reading::More, read, cx);
    }

    fn settle(
        &mut self,
        kind: Reading,
        read: Task<Result<NoteItems, String>>,
        cx: &mut Context<Self>,
    ) {
        let task = cx.spawn(async move |list, cx| {
            let read = read.await;
            let shown = list.update(cx, |list, cx| {
                list.reading = None;
                match read {
                    Ok(items) => {
                        list.keeps_files |= kind == Reading::Items && !list.is_stale;
                        list.items = Some(Rc::new(items));
                        list.error = None;
                    }
                    Err(error) => {
                        tracing::error!(%error, "the notes could not be listed");
                        list.error = Some(error.into());
                    }
                }
                if list.is_stale {
                    list.reload(cx);
                }
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the view closed before its notes were read");
            }
        });
        self.reading = Some((kind, task));
        cx.notify();
    }
}

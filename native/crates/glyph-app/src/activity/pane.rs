use std::{collections::HashMap, rc::Rc, sync::Arc, time::Duration};

use glyph_core::{
    folio::{FolioItem, FolioQuery, FolioScope},
    settings::FileTreeSortMode,
};
use gpui::{
    AppContext as _, Context, Entity, ListAlignment, ListState, Pixels, SharedString, Size,
    Subscription, Task, Window, px,
};

use super::{grid::Grid, preview::ShownLine};
use crate::{
    notes::{Covers, Extras, ListedFiles, NoteItems, NoteList, NoteQuery},
    shell::ShellContext,
};

pub(super) const THUMBNAIL_HEIGHT: f32 = 64.;
const ENTRANCE: Duration = Duration::from_millis(600);
const WIDEST_CARD: f32 = 380.;
const NARROWEST_PICTURE: f32 = 100.;
const OVERDRAW: f32 = 300.;
const LOAD_AHEAD_ROWS: usize = 6;
const LEAST_ROW: f32 = 140.;
const LOOK_AHEAD_ROWS: usize = 2;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Collection {
    Inbox,
    Archive,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Item {
    Title,
    Empty,
    Cards(usize),
    More,
    End,
}

pub(super) struct Preview {
    pub note: Arc<FolioItem>,
    pub width: Pixels,
    pub limit: usize,
    pub lines: Rc<Vec<ShownLine>>,
}

pub struct ActivityPane {
    pub(super) collection: Collection,
    pub(super) context: ShellContext,
    pub(super) notes: Entity<NoteList>,
    pub(super) extras: Entity<Extras>,
    pub(super) covers: Entity<Covers>,
    pub(super) list: ListState,
    pub(super) items: Vec<Item>,
    pub(super) shown: Rc<NoteItems>,
    pub(super) grid: Grid,
    pub(super) viewport: Size<Pixels>,
    pub(super) selected: Option<SharedString>,
    pub(super) previews: HashMap<String, Preview>,
    pub(super) is_new: bool,
    entrance: Option<Task<()>>,
    _changes: Vec<Subscription>,
}

impl ActivityPane {
    pub fn new(
        collection: Collection,
        context: ShellContext,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let notes = cx.new(|cx| NoteList::new(context.access(), &context.changes, cx));
        let extras = cx.new(|cx| Extras::new(context.access(), &context.changes, cx));
        let covers =
            cx.new(|cx| Covers::new(WIDEST_CARD, THUMBNAIL_HEIGHT, cx).from_top(NARROWEST_PICTURE));
        let changes = vec![
            cx.observe(&context.files, |_, _, cx| cx.notify()),
            cx.observe(&context.sidebar, |_, _, cx| cx.notify()),
            cx.observe(&notes, |_, _, cx| cx.notify()),
            cx.observe(&extras, |pane, _, cx| {
                pane.list.remeasure();
                cx.notify();
            }),
            cx.observe(&covers, |_, _, cx| cx.notify()),
        ];
        Self {
            collection,
            context,
            notes,
            extras,
            covers,
            list: ListState::new(0, ListAlignment::Top, px(OVERDRAW)),
            items: Vec::new(),
            shown: Rc::default(),
            grid: Grid::default(),
            viewport: Size::default(),
            selected: None,
            previews: HashMap::new(),
            is_new: true,
            entrance: None,
            _changes: changes,
        }
    }

    pub(super) fn scope(&self, cx: &Context<Self>) -> Option<FolioScope> {
        let settings = self.context.settings(cx);
        match self.collection {
            Collection::Archive => settings.archive.enabled.then_some(FolioScope::Archive),
            Collection::Inbox => {
                let folder = settings.note_creation.default_folder.clone();
                folder
                    .filter(|folder| !folder.is_empty())
                    .map(FolioScope::Folder)
            }
        }
    }

    pub(super) fn sync(&mut self, scope: FolioScope, window: &Window, cx: &mut Context<Self>) {
        let query = NoteQuery {
            notes: FolioQuery {
                scope,
                sort: FileTreeSortMode::ModifiedDesc,
                ..FolioQuery::default()
            },
            files: ListedFiles::None,
            templates_folder: self.context.settings(cx).templates.folder.clone(),
        };
        self.notes.update(cx, |notes, cx| notes.show(query, cx));
        let shown = self.notes.read(cx).items().cloned().unwrap_or_default();
        let grid = Grid::fit(self.viewport.width, window.viewport_size().width);
        let count = shown.items.len();
        let mut items = vec![Item::Title];
        if count == 0 {
            items.push(Item::Empty);
        }
        items.extend((0..grid.rows(count)).map(Item::Cards));
        if shown.has_more() {
            items.push(Item::More);
        }
        items.push(Item::End);
        if items != self.items {
            let top = self.list.logical_scroll_top();
            let keeps_place = !self.items.is_empty();
            self.list.reset(items.len());
            if keeps_place {
                self.list.scroll_to(top);
            }
        } else if grid != self.grid || !Rc::ptr_eq(&shown, &self.shown) {
            self.list.remeasure();
        }
        (self.items, self.shown, self.grid) = (items, shown, grid);
        if self.is_new && count > 0 && self.entrance.is_none() {
            self.entrance = Some(self.settle_in(cx));
        }
    }

    fn settle_in(&self, cx: &Context<Self>) -> Task<()> {
        let settled = cx.background_executor().timer(ENTRANCE);
        cx.spawn(async move |pane, cx| {
            settled.await;
            if let Err(error) = pane.update(cx, |pane, _| pane.is_new = false) {
                tracing::debug!(%error, "the notes closed while they were appearing");
            }
        })
    }

    pub(super) fn want_near(&self, cx: &mut Context<Self>) {
        let rows = (self.viewport.height / px(LEAST_ROW)).ceil() as usize + LOOK_AHEAD_ROWS;
        let first = self.list.logical_scroll_top().item_ix.saturating_sub(1);
        let count = self.shown.items.len();
        if self.shown.has_more() && first + rows + LOAD_AHEAD_ROWS >= self.grid.rows(count) {
            self.read_more(cx);
        }
        let near = self.grid.row(first, count).start..self.grid.row(first + rows, count).end;
        let shown = self.shown.clone();
        self.extras.update(cx, |extras, cx| {
            let notes = shown.items[near].iter().map(|note| {
                let updated = note.updated.as_deref().unwrap_or_default();
                (note.note_path.as_str(), updated)
            });
            extras.want(notes, cx);
        });
    }

    pub(super) fn read_more(&self, cx: &mut Context<Self>) {
        self.notes.update(cx, |notes, cx| notes.read_more(cx));
    }
}

use std::{collections::HashMap, ops::Range, rc::Rc, sync::Arc};

use glyph_core::{
    folio::FolioItem,
    settings::{FolioArea, FolioDetail},
};
use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, SharedString, Subscription, Window, px,
};
use gpui_base::VirtualListScrollHandle;
use gpui_component::input::{InputEvent, InputState};

use super::{
    filter::filter_keys,
    preview::preview_text,
    rename::{ActiveRename, SoughtRow},
    rows::{RowHeights, Rows},
    source::Source,
};
use crate::{
    app::minute,
    notes::{Covers, Extras, NoteList},
    shell::ShellContext,
    t,
    theme::ActiveTheme as _,
    ui::translated_input,
};

const THUMBNAIL_PIXELS: f32 = 56.;
const LOOK_AHEAD: usize = 4;
const KEPT_PREVIEWS: usize = 400;

pub(super) struct NextNote {
    pub after: SharedString,
    pub text: SharedString,
}

pub struct FolioPane {
    pub(super) context: ShellContext,
    pub(super) list: Entity<NoteList>,
    pub(super) extras: Entity<Extras>,
    pub(super) covers: Entity<Covers>,
    pub(super) filter: Entity<InputState>,
    pub(super) is_filter_revealed: bool,
    pub(super) focus: FocusHandle,
    pub(super) scroll: VirtualListScrollHandle,
    is_open_sought: bool,
    pub(super) source: Source,
    pub(super) rows: Rows,
    pub(super) open: Option<SharedString>,
    pub(super) hovered: Option<SharedString>,
    pub(super) dragged: Option<SharedString>,
    pub(super) rename: Option<ActiveRename>,
    pub(super) sought: Option<SoughtRow>,
    pub(super) next: Option<NextNote>,
    previews: HashMap<String, (Arc<FolioItem>, SharedString)>,
    _changes: Vec<Subscription>,
}

impl FolioPane {
    pub fn new(context: ShellContext, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = translated_input(|| t!("folio.filter"), window, cx);
        let list = cx.new(|cx| NoteList::new(context.access(), &context.changes, cx));
        let extras = cx.new(|cx| Extras::new(context.access(), &context.changes, cx));
        let covers = cx.new(|cx| Covers::new(THUMBNAIL_PIXELS, THUMBNAIL_PIXELS, cx));
        let clock = minute(cx).clone();
        let changes = vec![
            cx.observe(&context.sidebar, |_, _, cx| cx.notify()),
            cx.observe(&context.files, |_, _, cx| cx.notify()),
            cx.observe(&context.navigation, |_, _, cx| cx.notify()),
            cx.observe(&context.layout, |_, _, cx| cx.notify()),
            cx.observe(&clock, |_, _, cx| cx.notify()),
            cx.observe(&extras, |_, _, cx| cx.notify()),
            cx.observe(&covers, |_, _, cx| cx.notify()),
            cx.observe_in(&list, window, |pane, _, window, cx| {
                pane.open_loaded(window, cx);
                cx.notify();
            }),
            cx.subscribe(&filter, |pane, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    pane.is_filter_revealed |= !pane.shows(FolioDetail::FilterField, cx);
                    cx.notify();
                }
            }),
            filter_keys(&filter, window, cx),
        ];
        Self {
            source: Source::of(&context, cx),
            context,
            list,
            extras,
            covers,
            filter,
            is_filter_revealed: false,
            focus: cx.focus_handle().tab_stop(true),
            scroll: VirtualListScrollHandle::new(),
            is_open_sought: false,
            rows: Rows::default(),
            open: None,
            hovered: None,
            dragged: None,
            rename: None,
            sought: None,
            next: None,
            previews: HashMap::new(),
            _changes: changes,
        }
    }

    pub(super) fn filter_text(&self, cx: &App) -> SharedString {
        self.filter.read(cx).value()
    }

    pub(super) fn shows(&self, detail: FolioDetail, cx: &App) -> bool {
        let visibility = &self.context.settings(cx).ui.folio_visibility;
        visibility.shows(FolioArea::List, detail)
    }

    pub(super) fn item(&self, index: usize) -> Option<&Arc<FolioItem>> {
        self.rows.items.items.get(index)
    }

    pub(super) fn selected(&self) -> Option<usize> {
        self.rows.index_of(self.open.as_deref()?)
    }

    pub(super) fn is_read(&self) -> bool {
        self.rows.items.query.notes.scope == self.source.scope && self.rows.items.pages() > 0
    }

    pub(super) fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let source = Source::of(&self.context, cx);
        let moved = source.scope != self.source.scope;
        self.source = source;
        let query = self.source.query(&self.filter_text(cx), &self.context, cx);
        self.list.update(cx, |list, cx| list.show(query, cx));
        let heights = RowHeights::of(cx.theme());
        let items = self.list.read(cx).items().cloned();
        let is_new = match &items {
            Some(items) => !Rc::ptr_eq(items, &self.rows.items),
            None => true,
        };
        let was_read = self.is_read();
        let was_at = is_new.then(|| self.selected());
        let visibility = self.context.settings(cx).ui.folio_visibility.clone();
        let is_reshaped = visibility != self.rows.visibility;
        if is_new || is_reshaped || heights != self.rows.heights {
            let items = items.unwrap_or_default();
            self.rows = Rows::new(items, heights, visibility, &self.source);
        }
        let open = self.context.open_path(cx).map(SharedString::from);
        let is_other = open != self.open;
        self.open = open;
        let has_moved = was_at.is_some_and(|was_at| was_at != self.selected());
        let shows_open = is_other || has_moved || is_reshaped || (!was_read && self.is_read());
        if moved {
            self.scroll.base_handle().set_offset(Default::default());
        }
        self.is_open_sought |= shows_open;
        if self.is_open_sought {
            if self.scroll.base_handle().bounds().size.height > px(0.) {
                self.is_open_sought = false;
                if let Some(selected) = self.selected() {
                    self.show_row(selected, cx);
                }
            } else {
                cx.on_next_frame(window, |_, _, cx| cx.notify());
            }
        }
        self.sync_rename(window, cx);
        self.covers.update(cx, |covers, cx| covers.trim(window, cx));
        if !cx.has_active_drag() {
            self.dragged = None;
        }
    }

    pub(super) fn show_row(&self, index: usize, _: &App) {
        let handle = self.scroll.base_handle();
        let height = handle.bounds().size.height;
        let mut offset = handle.offset();
        offset.y = -self.rows.offset_showing(index, -offset.y, height);
        handle.set_offset(offset);
    }

    pub(super) fn want_extras(&self, shown: &Range<usize>, cx: &mut Context<Self>) {
        if !self.shows(FolioDetail::Image, cx) && !self.shows(FolioDetail::TaskProgress, cx) {
            return;
        }
        let items = self.rows.items.clone();
        let first = shown.start.saturating_sub(1 + LOOK_AHEAD);
        let last = (shown.end + LOOK_AHEAD).min(items.items.len());
        self.extras.update(cx, |extras, cx| {
            let notes = items.items[first..last]
                .iter()
                .filter(|item| item.is_markdown)
                .map(|item| {
                    let updated = item.updated.as_deref().unwrap_or_default();
                    (item.note_path.as_str(), updated)
                });
            extras.want(notes, cx);
        });
    }

    pub(super) fn preview(&mut self, item: &Arc<FolioItem>) -> SharedString {
        if let Some((from, text)) = self.previews.get(&item.note_path)
            && from == item
        {
            return text.clone();
        }
        if self.previews.len() >= KEPT_PREVIEWS {
            self.previews.clear();
        }
        let text: SharedString = match preview_text(&item.preview) {
            text if text.is_empty() => t!("folio.noPreview"),
            text => text.into(),
        };
        let kept = (item.clone(), text.clone());
        self.previews.insert(item.note_path.clone(), kept);
        text
    }

    pub(super) fn open_note(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.context.open_file(path.to_owned(), cx);
        self.focus_later(window, cx);
    }

    pub(super) fn focus_later(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        cx.on_next_frame(window, |pane, window, cx| pane.focus.focus(window, cx));
    }

    pub(super) fn create_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let folder = self.source.new_note_folder();
        if self.source.names_new_notes() {
            self.clear_filter(window, cx);
        }
        self.context.create_note(&folder, None, true, window, cx);
    }
}

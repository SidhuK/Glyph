mod cells;
mod drag;
mod editing;
mod editor;
mod group_row;
mod header;
mod items;
mod layout;
mod render;
mod resizing;
mod row;
mod values;

use std::rc::Rc;

use gpui::{
    AppContext as _, Axis, Context, Entity, Pixels, ScrollHandle, SharedString, Size, Subscription,
    UniformListScrollHandle, Window, px,
};

use self::{
    drag::DragState,
    editing::{CellPlace, Editing, Receipt},
    items::TableItems,
    layout::TableLayout,
    resizing::Resizing,
};
use super::state::{ActiveView, Collections};
use crate::ui::{AppearancePicker, AppearancePickerEvent, show_span};

pub(super) const ROW_HEIGHT: f32 = 36.;
pub(super) const HEADER_HEIGHT: f32 = 34.;
const COLUMN_MARGIN: f32 = 40.;
const LOAD_AHEAD: usize = 12;

struct Shown {
    active: Rc<ActiveView>,
    revision: usize,
    items: Rc<TableItems>,
}

pub struct Table {
    collections: Entity<Collections>,
    shown: Option<Shown>,
    layout: Rc<TableLayout>,
    scroll: ScrollHandle,
    rows: UniformListScrollHandle,
    viewport: Size<Pixels>,
    editing: Option<Editing>,
    receipt: Option<Receipt>,
    returning: Option<CellPlace>,
    resizing: Option<Resizing>,
    drag: DragState,
    _changes: Subscription,
}

impl Table {
    pub fn new(collections: Entity<Collections>, cx: &mut Context<Self>) -> Self {
        Self {
            shown: None,
            layout: Rc::default(),
            scroll: ScrollHandle::new(),
            rows: UniformListScrollHandle::new(),
            viewport: gpui::size(Pixels::MAX, Pixels::MAX),
            editing: None,
            receipt: None,
            returning: None,
            resizing: None,
            drag: DragState::default(),
            _changes: cx.observe(&collections, |_, _, cx| cx.notify()),
            collections,
        }
    }

    fn active(&self) -> Option<&Rc<ActiveView>> {
        self.shown.as_ref().map(|shown| &shown.active)
    }

    fn sync(&mut self, cx: &mut Context<Self>) -> bool {
        let collections = self.collections.read(cx);
        let Some(active) = collections.active().filter(|active| !active.is_board()) else {
            return false;
        };
        let revision = collections.rows().revision();
        let is_current = self
            .shown
            .as_ref()
            .is_some_and(|shown| shown.revision == revision && Rc::ptr_eq(&shown.active, active));
        if is_current {
            return true;
        }
        let active = active.clone();
        let is_same_view = self
            .active()
            .is_some_and(|shown| shown.view.id == active.view.id);
        if !is_same_view {
            self.editing = None;
            self.scroll.set_offset(Default::default());
            self.rows
                .0
                .borrow()
                .base_handle
                .set_offset(Default::default());
        }
        let order = active
            .group
            .as_ref()
            .and_then(|group| active.view.board_card_order.get(&group.id));
        let items = Rc::new(TableItems::new(collections.rows().items(), &active, order));
        self.shown = Some(Shown {
            active,
            revision,
            items,
        });
        self.arrange();
        true
    }

    fn arrange(&mut self) {
        if let Some(shown) = &self.shown {
            let resized = self.resizing.as_ref().map(Resizing::shown);
            self.layout = Rc::new(TableLayout::new(&shown.active, resized));
        }
    }

    fn overflow(&self) -> Pixels {
        (self.layout.min_width() - self.viewport.width).max(gpui::px(0.))
    }

    fn scrolled(&self) -> Pixels {
        (-self.scroll.offset().x).clamp(gpui::px(0.), self.overflow())
    }

    fn show_row(&self, index: usize, cx: &mut Context<Self>) {
        let top = px(ROW_HEIGHT * index as f32);
        let span = top - px(ROW_HEIGHT)..top + px(ROW_HEIGHT * 2.);
        show_span(&self.rows.0.borrow().base_handle, Axis::Vertical, span);
        cx.notify();
    }

    fn show_column(&self, id: &str, cx: &mut Context<Self>) {
        let (layout, pinned) = (&self.layout, self.layout.pinned_count());
        let mut columns = layout.columns.iter();
        let index = columns.position(|column| column.column.id == id);
        let Some(index) = index.filter(|index| *index >= pinned) else {
            return;
        };
        let left = layout.width_of(pinned..index);
        let right = layout.width_of(0..index + 1);
        let span = left - px(COLUMN_MARGIN)..right + px(COLUMN_MARGIN);
        show_span(&self.scroll, Axis::Horizontal, span);
        cx.notify();
    }

    fn select(&mut self, path: &str, cx: &mut Context<Self>) {
        let path = SharedString::from(path.to_owned());
        self.collections
            .update(cx, |collections, cx| collections.select_row(Some(path), cx));
    }

    fn open(&mut self, path: &str, cx: &mut Context<Self>) {
        self.select(path, cx);
        let context = self.collections.read(cx).context().clone();
        context.peek_or_open(path.to_owned(), cx);
    }

    fn toggle_sort(&mut self, column: &str, cx: &mut Context<Self>) {
        let column = column.to_owned();
        self.collections.update(cx, |collections, cx| {
            collections.toggle_sort(&column, cx);
        });
    }

    fn pick_icon(&mut self, column: String, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.layout.columns.iter();
        let mut shown = shown.filter(|shown| shown.column.id == column);
        let icon = shown.next().and_then(|shown| shown.column.icon.clone());
        let picker = cx.new(|cx| AppearancePicker::new(icon.map(Into::into), window, cx));
        let context = self.collections.read(cx).context().clone();
        let collections = self.collections.clone();
        context.pick_icon(picker, window, cx, move |_, event, _, cx| {
            let icon = match event {
                AppearancePickerEvent::Icon(icon) => Some(icon.to_string()),
                AppearancePickerEvent::Reset => None,
                AppearancePickerEvent::Color(_) => return,
            };
            collections.update(cx, |collections, cx| {
                collections.set_column_icon(&column, icon, cx);
            });
        });
    }

    fn load_near(&self, last: usize, cx: &mut Context<Self>) {
        let count = self
            .shown
            .as_ref()
            .map_or(0, |shown| shown.items.items.len());
        if last + LOAD_AHEAD >= count {
            self.collections
                .update(cx, |collections, cx| collections.load_more(cx));
        }
    }
}

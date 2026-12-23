mod added;
mod basis;
mod card;
mod card_view;
mod carry;
mod drag;
mod empty;
mod face;
mod follow;
mod geometry;
mod glide;
mod lane;
mod lane_menu;
mod laying_out;
mod render;

use std::{rc::Rc, sync::Arc, time::Instant};

use glyph_core::{
    api::DatabaseRow,
    databases::{
        board::{BoardLane, LaneState},
        board_order::CardOrder,
    },
};
use gpui::{
    AppContext as _, Context, Entity, Pixels, ScrollHandle, SharedString, Size, Subscription,
};

use self::{
    added::Added,
    basis::Basis,
    card::CardLook,
    carry::Carry,
    drag::DragState,
    face::CardFace,
    geometry::{COVER_HEIGHT, LANE_WIDTH, Stack},
    glide::Glide,
};
use super::{
    chrome::Toolbar,
    lane_icon::LaneKind,
    state::{ActiveView, Collections},
};
use crate::{
    notes::{Covers, Extras},
    ui::TitleLines,
};

pub(super) struct Lane {
    pub id: SharedString,
    pub label: SharedString,
    pub state: LaneState,
    pub rows: Vec<Arc<DatabaseRow>>,
    pub faces: Vec<Rc<CardFace>>,
    pub stack: Stack,
}

struct Shown {
    active: Rc<ActiveView>,
    revision: usize,
    basis: Basis,
}

pub struct Board {
    collections: Entity<Collections>,
    shown: Option<Shown>,
    grouped: Vec<BoardLane>,
    lanes: Vec<Rc<Lane>>,
    loaded: Arc<CardOrder>,
    has_new_icons: bool,
    title_lines: TitleLines,
    extras: Entity<Extras>,
    covers: Entity<Covers>,
    scroll: ScrollHandle,
    viewport: Size<Pixels>,
    drag: DragState,
    carry: Carry,
    glide: Option<Glide>,
    opened: Option<Instant>,
    added: Option<Added>,
    toolbar: Entity<Toolbar>,
    _changes: Vec<Subscription>,
}

impl Board {
    pub fn new(
        collections: Entity<Collections>,
        toolbar: Entity<Toolbar>,
        cx: &mut Context<Self>,
    ) -> Self {
        let context = collections.read(cx).context().clone();
        let extras = cx.new(|cx| Extras::new(context.access(), &context.changes, cx));
        let covers = cx.new(|cx| Covers::new(LANE_WIDTH, COVER_HEIGHT, cx));
        let changes = vec![
            cx.observe(&collections, |_, _, cx| cx.notify()),
            cx.observe(&context.files, |board, _, cx| {
                board.has_new_icons = true;
                cx.notify();
            }),
            cx.observe(&extras, |_, _, cx| cx.notify()),
            cx.observe(&covers, |_, _, cx| cx.notify()),
        ];
        Self {
            collections,
            shown: None,
            grouped: Vec::new(),
            lanes: Vec::new(),
            loaded: Arc::default(),
            has_new_icons: false,
            title_lines: TitleLines::default(),
            extras,
            covers,
            scroll: ScrollHandle::new(),
            viewport: Size::default(),
            drag: DragState::default(),
            carry: Carry::new(cx.focus_handle()),
            glide: None,
            opened: None,
            added: None,
            toolbar,
            _changes: changes,
        }
    }

    fn active(&self) -> Option<&Rc<ActiveView>> {
        self.shown.as_ref().map(|shown| &shown.active)
    }

    fn kind(&self) -> LaneKind {
        let group = self.active().and_then(|active| active.group.as_ref());
        group.map_or(LaneKind::Plain, LaneKind::of)
    }

    fn look(&self, cx: &Context<Self>) -> CardLook {
        let collections = self.collections.read(cx);
        let context = collections.context();
        let is_beautiful = context.settings(cx).editor.beautiful_tags;
        CardLook {
            status_colors: collections.status_colors().clone(),
            tags: is_beautiful.then(|| context.tags.clone()),
        }
    }

    fn lane_ids(&self) -> Vec<String> {
        self.lanes.iter().map(|lane| lane.id.to_string()).collect()
    }

    fn select(&mut self, path: &SharedString, cx: &mut Context<Self>) {
        let path = path.clone();
        self.collections
            .update(cx, |collections, cx| collections.select_row(Some(path), cx));
    }

    fn open(&mut self, path: &SharedString, cx: &mut Context<Self>) {
        self.select(path, cx);
        let context = self.collections.read(cx).context().clone();
        context.peek_or_open(path.to_string(), cx);
    }
}

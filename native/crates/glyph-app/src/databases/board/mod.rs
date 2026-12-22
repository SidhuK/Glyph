mod basis;
mod card;
mod card_view;
mod covers;
mod drag;
mod empty;
mod extras;
mod face;
mod geometry;
mod glide;
mod lane;
mod lane_menu;
mod laying_out;
mod render;

pub use covers::read_picture;

use std::{rc::Rc, sync::Arc};

use glyph_core::{
    api::DatabaseRow,
    databases::{
        board::{BoardLane, LaneState},
        board_order::CardOrder,
    },
};
use gpui::{Context, Entity, Pixels, ScrollHandle, SharedString, Size, Subscription};

use self::{
    basis::Basis, card::CardLook, covers::Covers, drag::DragState, extras::Extras, face::CardFace,
    geometry::Stack, glide::Glide,
};
use super::{
    chrome::Toolbar,
    lane_icon::LaneKind,
    state::{ActiveView, Collections},
    text_measure::TitleLines,
};
use crate::shell::SpaceEvent;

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
    extras: Extras,
    covers: Covers,
    scroll: ScrollHandle,
    viewport: Size<Pixels>,
    drag: DragState,
    glide: Option<Glide>,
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
        let changes = vec![
            cx.observe(&collections, |_, _, cx| cx.notify()),
            cx.observe(&context.files, |board, _, cx| {
                board.has_new_icons = true;
                cx.notify();
            }),
            cx.on_release(|board, cx| board.covers.release(cx)),
            cx.subscribe(&context.changes, |board, _, event, _| {
                if let SpaceEvent::Changed(refresh) = event {
                    board.extras.forget(refresh);
                }
            }),
        ];
        Self {
            collections,
            shown: None,
            grouped: Vec::new(),
            lanes: Vec::new(),
            loaded: Arc::default(),
            has_new_icons: false,
            title_lines: TitleLines::default(),
            extras: Extras::default(),
            covers: Covers::default(),
            scroll: ScrollHandle::new(),
            viewport: Size::default(),
            drag: DragState::default(),
            glide: None,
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
        context.open_file(path.to_string(), cx);
    }
}

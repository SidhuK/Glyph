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
mod render;

use std::{rc::Rc, sync::Arc};

use glyph_core::databases::{
    board::{LaneState, board_lanes},
    board_order::{CardOrder, loaded_cards, order_cards, order_lanes},
};
use gpui::{Context, Entity, Pixels, ScrollHandle, SharedString, Size, Subscription, Window};

use self::{
    card::CardLook,
    covers::Covers,
    drag::DragState,
    extras::Extras,
    face::{CardFace, FaceMaker},
    geometry::Stack,
    glide::Glide,
};
use super::{
    chrome::Toolbar,
    lane_icon::LaneKind,
    state::{ActiveView, Collections},
    text_measure::TitleLines,
};
use crate::{shell::SpaceEvent, theme::ActiveTheme as _};

pub(super) struct Lane {
    pub id: SharedString,
    pub label: SharedString,
    pub state: LaneState,
    pub faces: Vec<Rc<CardFace>>,
    pub stack: Stack,
}

struct Shown {
    active: Rc<ActiveView>,
    revision: usize,
}

pub struct Board {
    collections: Entity<Collections>,
    shown: Option<Shown>,
    lanes: Vec<Rc<Lane>>,
    loaded: Arc<CardOrder>,
    is_stale: bool,
    title_lines: TitleLines,
    text_size: Pixels,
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
                board.is_stale = true;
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
            lanes: Vec::new(),
            loaded: Arc::default(),
            is_stale: false,
            title_lines: TitleLines::default(),
            text_size: Pixels::ZERO,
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

    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let collections = self.collections.read(cx);
        let Some(active) = collections.active().filter(|active| active.is_board()) else {
            return false;
        };
        let text_size = cx.theme().scale.text.sm;
        let revision = collections.rows().revision();
        let is_current = self
            .shown
            .as_ref()
            .is_some_and(|shown| shown.revision == revision && Rc::ptr_eq(&shown.active, active));
        if is_current && !self.is_stale && self.text_size == text_size {
            return true;
        }
        let active = active.clone();
        let is_same_view = self
            .active()
            .is_some_and(|shown| shown.view.id == active.view.id);
        if !is_same_view {
            self.scroll.set_offset(Default::default());
        }
        self.text_size = text_size;
        self.title_lines.fit(text_size);
        self.lay_out(&active, window, cx);
        self.is_stale = false;
        self.shown = Some(Shown { active, revision });
        self.read_extras(cx);
        self.remember(window, cx);
        true
    }

    fn lay_out(&mut self, active: &ActiveView, window: &mut Window, cx: &mut Context<Self>) {
        let Some(group) = &active.group else {
            self.lanes.clear();
            return;
        };
        let rows = self.collections.read(cx).rows().items().clone();
        let saved = active.view.board_lane_order.get(&group.id);
        let saved = saved.map(Vec::as_slice).unwrap_or_default();
        let mut lanes = order_lanes(board_lanes(&rows, group, saved), saved);
        if let Some(order) = active.view.board_card_order.get(&group.id) {
            order_cards(&mut lanes, order);
        }
        self.loaded = Arc::new(loaded_cards(&lanes));
        let maker = FaceMaker::new(self, active, group);
        let lanes = lanes.into_iter().map(|lane| {
            let faces = lane.rows.iter();
            let faces: Vec<_> = faces
                .map(|row| Rc::new(maker.face(row, &lane, window, cx)))
                .collect();
            Rc::new(Lane {
                stack: Stack::new(faces.iter().map(|face| face.height).collect()),
                id: lane.id.into(),
                label: lane.label.into(),
                state: lane.state,
                faces,
            })
        });
        self.lanes = lanes.collect();
    }

    fn remember(&self, window: &mut Window, cx: &mut Context<Self>) {
        let (lanes, cards) = (self.lane_ids(), self.loaded.clone());
        let collections = self.collections.clone();
        window.defer(cx, move |_, cx| {
            collections.update(cx, |collections, cx| {
                collections.remember_board(&lanes, &cards, cx);
            });
        });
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

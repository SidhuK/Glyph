use std::rc::Rc;

use gpui::{
    App, Context, DragMoveEvent, ImageSource, IntoElement, Pixels, Point, Render, SharedString,
    Window, div, prelude::*, px,
};

use super::{
    Board, Lane,
    card::{CardLook, render_face},
    face::CardFace,
    geometry::{LANE_WIDTH, content_point, place_at},
};
use crate::{
    databases::state::RowMove,
    theme::{ActiveTheme as _, color::mix, ring},
    ui::{edge_step, landed, scrolled_by},
};

#[derive(Clone)]
pub struct DraggedCard {
    pub face: Rc<CardFace>,
    pub lane: SharedString,
    pub look: CardLook,
    pub picture: Option<ImageSource>,
}

pub struct CardGhost(DraggedCard);

impl DraggedCard {
    pub fn ghost(&self) -> CardGhost {
        CardGhost(self.clone())
    }
}

impl Render for CardGhost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let mut shadow = theme.floating_shadow();
        shadow.push(ring(1., theme.colors.border_default));
        div()
            .w(px(LANE_WIDTH))
            .h(self.0.face.height)
            .rounded(theme.radius.r8)
            .bg(card_fill(cx))
            .shadow(shadow)
            .font_family(theme.fonts.ui.clone())
            .child(render_face(
                &self.0.face,
                &self.0.look,
                self.0.picture.clone(),
                true,
                cx,
            ))
    }
}

pub fn card_fill(cx: &App) -> gpui::Hsla {
    let theme = cx.theme();
    let colors = theme.colors;
    match theme.is_dark() {
        true => mix(colors.text_primary, 5., colors.bg_primary),
        false => colors.bg_primary,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Aim {
    pub lane: SharedString,
    pub before: Option<SharedString>,
}

#[derive(Default)]
pub struct DragState {
    held: Option<(SharedString, SharedString)>,
    aim: Option<Aim>,
    step: Point<Pixels>,
    is_running: bool,
    is_carried: bool,
}

impl DragState {
    fn is_shown(&self, cx: &App) -> bool {
        self.is_carried || cx.has_active_drag()
    }

    pub(super) fn carry(&mut self, held: (SharedString, SharedString), aim: Aim) {
        self.held = Some(held);
        self.aim = Some(aim);
        self.is_carried = true;
    }

    pub(super) fn let_go(&mut self) -> Option<Aim> {
        self.is_carried = false;
        self.held = None;
        self.aim.take()
    }
}

impl Board {
    pub(super) fn hold(&mut self, dragged: &DraggedCard) {
        self.drag.held = Some((dragged.lane.clone(), dragged.face.path.clone()));
        self.drag.aim = None;
    }

    pub(super) fn is_held(&self, lane: &Lane, path: &SharedString, cx: &App) -> bool {
        let held = self.drag.held.as_ref().filter(|_| self.drag.is_shown(cx));
        held.is_some_and(|(from, held)| *from == lane.id && held == path)
    }

    pub(super) fn is_aimed_at_card(&self, lane: &Lane, path: &SharedString, cx: &App) -> bool {
        let aim = self.drag.aim.as_ref().filter(|_| self.drag.is_shown(cx));
        aim.is_some_and(|aim| aim.lane == lane.id && aim.before.as_ref() == Some(path))
    }

    pub(super) fn is_aimed_at_lane(&self, lane: &Lane, cx: &App) -> bool {
        let aim = self.drag.aim.as_ref().filter(|_| self.drag.is_shown(cx));
        aim.is_some_and(|aim| aim.lane == lane.id && aim.before.is_none())
    }

    fn aim_at(&self, position: Point<Pixels>) -> Option<Aim> {
        let bounds = self.scroll.bounds();
        if !bounds.contains(&position) {
            return None;
        }
        let place = content_point(position, bounds.origin, self.scroll.offset());
        let stacks: Vec<_> = self.lanes.iter().map(|lane| &lane.stack).collect();
        let (lane, card) = place_at(place, &stacks)?;
        let lane = &self.lanes[lane];
        Some(Aim {
            lane: lane.id.clone(),
            before: card.map(|card| lane.faces[card].path.clone()),
        })
    }

    pub(super) fn drag_over(
        &mut self,
        event: &DragMoveEvent<DraggedCard>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let position = event.event.position;
        let aim = self.aim_at(position);
        if self.drag.aim != aim {
            self.drag.aim = aim;
            cx.notify();
        }
        self.drag.step = edge_step(position, event.bounds);
        if self.drag.step != Point::default() && !self.drag.is_running {
            self.drag.is_running = true;
            self.scroll_drag(window, cx);
        }
    }

    fn scroll_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !cx.has_active_drag() || self.drag.step == Point::default() {
            self.drag.step = Point::default();
            self.drag.is_running = false;
            return;
        }
        let offset = scrolled_by(
            self.scroll.offset(),
            self.drag.step,
            self.scroll.max_offset(),
        );
        if offset != self.scroll.offset() {
            self.scroll.set_offset(offset);
            self.drag.aim = self.aim_at(window.mouse_position());
            cx.notify();
        }
        cx.on_next_frame(window, |board, window, cx| board.scroll_drag(window, cx));
    }

    pub(super) fn drop_card(&mut self, dragged: &DraggedCard, cx: &mut Context<Self>) {
        cx.notify();
        let Some(aim) = self.drag.aim.take() else {
            return;
        };
        let own = Some(&dragged.face.path);
        if aim.lane == dragged.lane && aim.before.as_ref() == own {
            return;
        }
        landed(cx);
        self.move_card(
            dragged.face.path.clone(),
            dragged.lane.clone(),
            aim.lane,
            aim.before,
            cx,
        );
    }

    pub(super) fn move_card(
        &mut self,
        path: SharedString,
        source: SharedString,
        target: SharedString,
        before: Option<SharedString>,
        cx: &mut Context<Self>,
    ) {
        let request = RowMove {
            path,
            source,
            target,
            before,
            loaded: self.loaded.clone(),
            leads: false,
        };
        self.collections
            .update(cx, |collections, cx| collections.move_row(request, cx));
    }
}

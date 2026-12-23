use gpui::{Context, FocusHandle, KeyDownEvent, Pixels, SharedString, Window, point, px};

use super::{
    Board, Lane,
    drag::Aim,
    geometry::{BOARD_TOP, LANE_PITCH, lane_left},
};

const SCROLL_ROOM: Pixels = px(48.);

struct Carried {
    lane: SharedString,
    path: SharedString,
    home: (usize, usize),
    to: (usize, usize),
}

struct Settling {
    lane: SharedString,
    path: SharedString,
    focus: FocusHandle,
}

pub struct Carry {
    pub(super) focus: FocusHandle,
    card: Option<Carried>,
    settling: Option<Settling>,
}

fn scrolled_to(offset: Pixels, start: Pixels, end: Pixels, view: Pixels) -> Pixels {
    if start + offset < px(0.) {
        -start
    } else if end + offset > view {
        view - end
    } else {
        offset
    }
}

impl Carry {
    pub fn new(focus: FocusHandle) -> Self {
        Self {
            focus,
            card: None,
            settling: None,
        }
    }

    pub fn is_carrying(&self) -> bool {
        self.card.is_some()
    }

    pub fn focus_of(&self, lane: &Lane, path: &SharedString) -> Option<&FocusHandle> {
        let settling = self.settling.as_ref()?;
        (settling.lane == lane.id && settling.path == *path).then_some(&settling.focus)
    }
}

impl Board {
    pub(super) fn pick_up(
        &mut self,
        lane: &SharedString,
        path: &SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(column) = self.lanes.iter().position(|shown| shown.id == *lane) else {
            return;
        };
        let faces = &self.lanes[column].faces;
        let Some(index) = faces.iter().position(|face| face.path == *path) else {
            return;
        };
        self.carry.settling = None;
        self.carry.card = Some(Carried {
            lane: lane.clone(),
            path: path.clone(),
            home: (column, index),
            to: (column, index),
        });
        window.focus(&self.carry.focus, cx);
        self.aim_carried(cx);
    }

    fn aim_carried(&mut self, cx: &mut Context<Self>) {
        let Some(carried) = &self.carry.card else {
            return;
        };
        let (column, index) = carried.to;
        let Some(lane) = self.lanes.get(column).cloned() else {
            return;
        };
        let before = lane.faces.get(index).map(|face| face.path.clone());
        self.drag.carry(
            (carried.lane.clone(), carried.path.clone()),
            Aim {
                lane: lane.id.clone(),
                before,
            },
        );
        let top = px(BOARD_TOP) + lane.stack.top(index);
        let left = lane_left(column);
        let offset = self.scroll.offset();
        let view = self.viewport;
        self.scroll.set_offset(point(
            scrolled_to(offset.x, left, left + px(LANE_PITCH), view.width),
            scrolled_to(
                offset.y,
                (top - SCROLL_ROOM).max(px(0.)),
                top + SCROLL_ROOM,
                view.height,
            ),
        ));
        cx.notify();
    }

    fn step_carried(&mut self, columns: isize, rows: isize, cx: &mut Context<Self>) {
        let last_lane = self.lanes.len().saturating_sub(1);
        let Some(carried) = &mut self.carry.card else {
            return;
        };
        let column = carried.to.0.saturating_add_signed(columns).min(last_lane);
        let count = self.lanes.get(column).map_or(0, |lane| lane.faces.len());
        let mut row = carried.to.1.saturating_add_signed(rows).min(count);
        let is_same_place = (column, row) == (carried.home.0, carried.home.1 + 1);
        if is_same_place {
            row = if rows > 0 { row + 1 } else { row - 1 };
        }
        carried.to = (column, row.min(count));
        self.aim_carried(cx);
    }

    fn settle(&mut self, lane: SharedString, path: SharedString, cx: &mut Context<Self>) {
        self.carry.settling = Some(Settling {
            lane,
            path,
            focus: cx.focus_handle(),
        });
        cx.notify();
    }

    pub(super) fn put_back(&mut self, cx: &mut Context<Self>) {
        if let Some(carried) = self.carry.card.take() {
            self.drag.let_go();
            self.settle(carried.lane, carried.path, cx);
        }
    }

    fn put_down(&mut self, cx: &mut Context<Self>) {
        let Some(carried) = self.carry.card.take() else {
            return;
        };
        let Some(aim) = self.drag.let_go() else {
            return;
        };
        self.settle(aim.lane.clone(), carried.path.clone(), cx);
        self.move_card(carried.path, carried.lane, aim.lane, aim.before, cx);
    }

    pub(super) fn follow_carry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_focused = self.carry.focus.is_focused(window);
        if self.carry.is_carrying() && !is_focused {
            self.put_back(cx);
            self.carry.settling = None;
        }
        let Some(settling) = &self.carry.settling else {
            return;
        };
        let has_arrived = self.lanes.iter().any(|lane| {
            lane.id == settling.lane && lane.faces.iter().any(|face| face.path == settling.path)
        });
        if is_focused && has_arrived {
            window.focus(&settling.focus.clone(), cx);
        }
    }

    pub(super) fn carry_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.carry.focus.is_focused(window) || !self.carry.is_carrying() {
            return;
        }
        match event.keystroke.key.as_str() {
            "left" => self.step_carried(-1, 0, cx),
            "right" => self.step_carried(1, 0, cx),
            "up" => self.step_carried(0, -1, cx),
            "down" => self.step_carried(0, 1, cx),
            "space" | "enter" => self.put_down(cx),
            "escape" => self.put_back(cx),
            _ => return,
        }
        cx.stop_propagation();
    }
}

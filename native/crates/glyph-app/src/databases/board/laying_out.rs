use std::{collections::HashMap, rc::Rc, sync::Arc};

use glyph_core::{
    api::DatabaseRow,
    databases::{
        board::{BoardLane, board_lanes},
        board_order::{loaded_cards, order_cards, order_lanes},
    },
};
use gpui::{Context, Window};

use super::{
    Board, Lane, Shown,
    basis::Basis,
    face::{CardFace, FaceMaker},
    geometry::Stack,
};
use crate::databases::state::ActiveView;

type MadeFaces<'a> = HashMap<&'a str, (&'a Arc<DatabaseRow>, &'a Rc<CardFace>)>;

impl Lane {
    fn made_faces(&self) -> MadeFaces<'_> {
        let made = self.rows.iter().zip(&self.faces);
        made.map(|(row, face)| (row.note_path.as_str(), (row, face)))
            .collect()
    }
}

impl Board {
    pub(super) fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let collections = self.collections.read(cx);
        let Some(active) = collections.active().filter(|active| active.is_board()) else {
            return false;
        };
        let revision = collections.rows().revision();
        let basis = Basis::of(active, collections.context(), cx);
        let shown = self.shown.as_ref();
        let is_grouped = shown
            .is_some_and(|shown| shown.revision == revision && Rc::ptr_eq(&shown.active, active));
        let keeps_faces = shown.is_some_and(|shown| shown.basis == basis);
        if is_grouped && keeps_faces && !self.has_new_icons && self.extras.read(cx).is_shown() {
            return true;
        }
        let active = active.clone();
        if shown.is_none_or(|shown| shown.active.view.id != active.view.id) {
            self.scroll.set_offset(Default::default());
        }
        self.title_lines.fit(basis.text_size);
        if !is_grouped {
            self.group(&active, cx);
        }
        self.lanes = self.make_lanes(&basis, keeps_faces, window, cx);
        self.extras.update(cx, |extras, _| extras.mark_shown());
        self.has_new_icons = false;
        self.shown = Some(Shown {
            active,
            revision,
            basis,
        });
        self.want_extras(cx);
        if !is_grouped {
            self.remember(window, cx);
        }
        true
    }

    fn want_extras(&self, cx: &mut Context<Self>) {
        let collections = self.collections.clone();
        self.extras.update(cx, |extras, cx| {
            let rows = collections.read(cx).rows().items().to_vec();
            let notes = rows
                .iter()
                .map(|row| (row.note_path.as_str(), row.updated.as_str()));
            extras.want(notes, cx);
        });
    }

    fn group(&mut self, active: &ActiveView, cx: &Context<Self>) {
        let Some(group) = &active.group else {
            self.grouped.clear();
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
        self.grouped = lanes;
    }

    fn make_lanes(
        &self,
        basis: &Basis,
        keeps_faces: bool,
        window: &mut Window,
        cx: &Context<Self>,
    ) -> Vec<Rc<Lane>> {
        let Some(group) = &basis.group else {
            return Vec::new();
        };
        let maker = FaceMaker::new(self, basis, group);
        let lanes = self.grouped.iter().map(|lane| {
            let before = self.lanes.iter().filter(|_| keeps_faces);
            let made = before
                .clone()
                .find(|before| *before.id == *lane.id)
                .map(|before| before.made_faces())
                .unwrap_or_default();
            Rc::new(self.make_lane(lane, &made, &maker, window, cx))
        });
        lanes.collect()
    }

    fn make_lane(
        &self,
        lane: &BoardLane,
        made: &MadeFaces,
        maker: &FaceMaker,
        window: &mut Window,
        cx: &Context<Self>,
    ) -> Lane {
        let faces = lane.rows.iter().map(|row| {
            let path = row.note_path.as_str();
            let known = made.get(path).filter(|(made_from, face)| {
                let is_same = Arc::ptr_eq(made_from, row) || *made_from == row;
                is_same && !self.extras.read(cx).has_changed(path) && maker.has_icon_of(face, cx)
            });
            match known {
                Some((_, face)) => (*face).clone(),
                None => Rc::new(maker.face(row, lane, window, cx)),
            }
        });
        let faces: Vec<_> = faces.collect();
        Lane {
            stack: Stack::new(faces.iter().map(|face| face.height).collect()),
            id: lane.id.clone().into(),
            label: lane.label.clone().into(),
            state: lane.state,
            rows: lane.rows.clone(),
            faces,
        }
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
}

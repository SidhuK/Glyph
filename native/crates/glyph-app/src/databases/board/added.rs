use glyph_core::api::DatabaseColumn;
use gpui::{Context, FocusHandle, SharedString, Window};

use super::{Board, Lane};

pub(super) struct Added {
    lane: SharedString,
    path: SharedString,
}

impl Board {
    pub(super) fn add_card(
        &mut self,
        group: Option<DatabaseColumn>,
        lane: SharedString,
        cx: &mut Context<Self>,
    ) {
        let place = group.map(|group| (group, lane.to_string()));
        let created = self
            .collections
            .update(cx, |collections, cx| collections.create_row(place, cx));
        cx.spawn(async move |board, cx| {
            let Some(path) = created.await else {
                return;
            };
            let shown = board.update(cx, |board, cx| {
                board.added = Some(Added { lane, path });
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the board closed before the note was created");
            }
        })
        .detach();
    }

    pub(super) fn focus_added(
        &mut self,
        lane: &Lane,
        path: &SharedString,
        focus: &FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_added = |added: &mut Added| added.lane == lane.id && added.path == *path;
        if self.added.take_if(is_added).is_some() {
            let focus = focus.clone();
            window.defer(cx, move |window, cx| window.focus(&focus, cx));
        }
    }
}

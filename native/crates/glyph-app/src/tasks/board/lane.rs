use std::ops::Range;

use glyph_core::tasks::board::TaskBoardLane;
use gpui::{
    AnyElement, Context, FontWeight, IntoElement, Pixels, SharedString, Window, div, prelude::*, px,
};

use super::LANE_HEADER;
use crate::{
    t,
    tasks::{
        pane::TasksPane,
        widgets::{TaskGlyph, status_label},
    },
    theme::{
        ActiveTheme as _,
        color::fade,
        motion::{Curve, SPRING_SMOOTH},
        ring,
    },
    ui::{animate, tabular},
};

const SLOT_HEIGHT: f32 = 62.;

impl TasksPane {
    fn render_lane_header(
        &self,
        lane: &TaskBoardLane,
        scrolled: Pixels,
        is_aimed: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        div()
            .absolute()
            .top(scrolled)
            .left_0()
            .flex()
            .w_full()
            .h(px(LANE_HEADER))
            .items_center()
            .gap(px(8.))
            .px(px(10.))
            .when(!is_aimed || scrolled > px(0.), |header| {
                header.bg(colors.bg_primary)
            })
            .text_size(theme.scale.text.sm)
            .child(TaskGlyph::new(lane.status))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text_primary)
                    .child(status_label(lane.status)),
            )
            .child(
                div()
                    .text_color(colors.text_tertiary)
                    .font_features(tabular())
                    .child(lane.records.len().to_string()),
            )
    }

    pub(super) fn render_lane(
        &mut self,
        lane: &TaskBoardLane,
        scrolled: Pixels,
        visible: Range<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_aimed = cx.has_active_drag() && self.board().aim == Some(lane.status);
        let holds_dragged = lane
            .records
            .iter()
            .any(|record| self.is_dragged(record, cx));
        let opens_slot = is_aimed && !holds_dragged;
        let slot = animate(
            format!("slot-{}", lane.status.as_str()),
            match opens_slot {
                true => SLOT_HEIGHT,
                false => 0.,
            },
            (SPRING_SMOOTH, Curve::SpringSmooth),
            window,
            cx,
        );
        let shown = self.board().shown_cards(&lane.records, visible);
        let cards: Vec<_> = lane.records[shown.range]
            .iter()
            .map(|record| self.render_card(record, window, cx))
            .collect();
        let header = self.render_lane_header(lane, scrolled, is_aimed, cx);
        let theme = cx.theme();
        let colors = theme.colors;
        let selector = format!("lane-{}", lane.status.as_str());
        div()
            .id(SharedString::from(lane.status.as_str()))
            .debug_selector(move || selector)
            .relative()
            .flex()
            .flex_1()
            .flex_col()
            .min_w_0()
            .pt(px(LANE_HEADER))
            .rounded(theme.radius.lg)
            .when(is_aimed, |lane| lane.bg(fade(colors.text_primary, 3.)))
            .child(div().flex_none().h(shown.above))
            .children(cards)
            .child(div().flex_none().h(shown.below))
            .when(slot > 0., |lane| {
                lane.child(
                    div()
                        .flex_none()
                        .h(px(slot))
                        .rounded(theme.radius.r8)
                        .bg(fade(colors.text_primary, 3.5))
                        .shadow(vec![ring(1., colors.border_light).inset()]),
                )
            })
            .when(lane.records.is_empty() && !opens_slot, |lane| {
                lane.child(
                    div()
                        .px(px(10.))
                        .py(px(8.))
                        .text_size(theme.scale.text.sm)
                        .text_color(colors.text_quaternary)
                        .child(t!("tasks.board.empty")),
                )
            })
            .child(header)
            .into_any_element()
    }
}

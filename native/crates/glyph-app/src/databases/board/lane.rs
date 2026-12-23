use std::{rc::Rc, time::Duration};

use glyph_core::databases::board::LaneState;
use gpui::{
    AnyElement, Context, FontWeight, IntoElement, Pixels, Role, SharedString, Window, div,
    linear_color_stop, linear_gradient, prelude::*, px,
};

use super::{
    Board, Lane,
    card::CardLook,
    geometry::{
        ADD_HEIGHT, BOARD_TOP, BODY_TOP, EMPTY_HEIGHT, HEADER_HEIGHT, LANE_WIDTH, lane_left,
    },
};
use crate::{
    assets::IconName,
    databases::lane_icon::LaneKind,
    t,
    theme::{ActiveTheme as _, motion::SNAPPY},
    ui::{FocusRing as _, Hinted as _, HoverFill, HoverFilled as _, Icon, Named as _, arrival},
};

pub(super) const LANE: &str = "board-lane";
const ARCHIVED_OPACITY: f32 = 0.82;
const HEADER_FADE: f32 = 6.;
const RISE: f32 = 12.;
const ARRIVAL: Duration = Duration::from_millis(900);
const STEP: Duration = Duration::from_millis(40);
const LATEST: Duration = Duration::from_millis(180);

fn lane_opacity(lane: &Lane) -> f32 {
    match lane.state {
        LaneState::Archived => ARCHIVED_OPACITY,
        LaneState::Open | LaneState::Done => 1.,
    }
}

impl Board {
    fn render_lane_header(&self, lane: &Rc<Lane>, cx: &mut Context<Self>) -> AnyElement {
        let title = self.render_lane_title(lane, cx);
        let handle = self.render_lane_handle(lane, cx);
        let has_button = self.kind() != LaneKind::Priority;
        let is_partial = self.collections.read(cx).rows().has_more();
        let is_target = self.is_aimed_at_lane(lane, cx);
        let theme = cx.theme();
        let (colors, text) = (theme.colors, theme.scale.text);
        let count = match is_partial {
            true => format!("{}+", lane.faces.len()),
            false => lane.faces.len().to_string(),
        };
        let canvas = linear_gradient(
            180.,
            linear_color_stop(colors.bg_primary, 1. - HEADER_FADE / HEADER_HEIGHT),
            linear_color_stop(colors.bg_primary.opacity(0.), 1.),
        );
        let scrolled = (-self.scroll.offset().y - px(BOARD_TOP)).max(px(0.));
        div()
            .absolute()
            .top(scrolled)
            .left_0()
            .flex()
            .w(px(LANE_WIDTH))
            .h(px(HEADER_HEIGHT))
            .items_center()
            .justify_between()
            .gap(px(8.))
            .pl(px(if has_button { 0. } else { 12. }))
            .pr(px(5.))
            .when(!is_target, |header| header.bg(canvas))
            .text_size(text.sm)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(colors.text_primary)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .opacity(lane_opacity(lane))
                    .gap(px(if has_button { 2. } else { 8. }))
                    .child(title)
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(colors.text_tertiary)
                            .child(count),
                    ),
            )
            .children(handle)
            .into_any_element()
    }

    fn render_add(&self, lane: &Lane, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let focus = self.add_focus(lane, window, cx).tab_stop(true);
        let theme = cx.theme();
        let colors = theme.colors;
        let hint = t!(
            "collections.laneMenu.addNote",
            lane = self.kind().label(&lane.label)
        );
        let id = lane.id.clone();
        let for_test = format!("add-card-{id}");
        div()
            .id("add-card")
            .debug_selector(move || for_test)
            .named(
                Role::Button,
                t!("collections.laneMenu.addNote", lane = lane.label.clone()),
            )
            .absolute()
            .top(lane.stack.end())
            .left_0()
            .flex()
            .w(px(LANE_WIDTH))
            .h(px(ADD_HEIGHT))
            .items_center()
            .gap(px(6.))
            .px(px(12.))
            .rounded(theme.radius.r8)
            .text_size(theme.scale.text.sm)
            .text_color(colors.text_tertiary)
            .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.r8))
            .hover(move |style| style.text_color(colors.text_secondary))
            .cursor_pointer()
            .track_focus(&focus)
            .inner_focus_ring(cx)
            .child(Icon::new(IconName::Add).size(theme.scale.icon.sm))
            .child(t!("collections.board.newNote"))
            .on_click(cx.listener(move |board, _, _, cx| {
                let group = board.active().and_then(|active| active.group.clone());
                board.add_card(group, id.clone(), cx);
            }))
            .hinted(hint)
            .into_any_element()
    }

    fn render_empty_lane(&self, lane: &Lane, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let text = match lane.state {
            LaneState::Archived => t!("collections.board.laneEmpty.archived"),
            LaneState::Done => t!("collections.board.laneEmpty.done"),
            LaneState::Open if Self::is_empty_lane(lane) => {
                t!("collections.board.laneEmpty.unassigned")
            }
            LaneState::Open => t!("collections.board.laneEmpty.default"),
        };
        div()
            .absolute()
            .top(px(HEADER_HEIGHT + BODY_TOP))
            .left_0()
            .flex()
            .w(px(LANE_WIDTH))
            .h(px(EMPTY_HEIGHT))
            .items_center()
            .justify_center()
            .p(px(12.))
            .text_center()
            .text_size(theme.scale.text.xs)
            .text_color(theme.colors.text_tertiary)
            .child(text)
            .into_any_element()
    }

    fn is_arriving(&mut self, cx: &Context<Self>) -> bool {
        let now = cx.background_executor().now();
        let opened = *self.opened.get_or_insert(now);
        now.saturating_duration_since(opened) < ARRIVAL
    }

    pub(super) fn render_lane(
        &mut self,
        index: usize,
        height: Pixels,
        look: &CardLook,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lane = self.lanes[index].clone();
        let shown = lane
            .stack
            .visible(-self.scroll.offset().y, self.viewport.height);
        let cards: Vec<_> = shown
            .map(|card| self.render_card(&lane, card, look, window, cx))
            .collect();
        let empty = lane
            .faces
            .is_empty()
            .then(|| self.render_empty_lane(&lane, cx));
        let is_target = self.is_aimed_at_lane(&lane, cx);
        let within = self.lane_focus(&lane, window, cx);
        let add = self.render_add(&lane, window, cx);
        let delay = (STEP * index as u32).min(LATEST);
        let shown = match self.is_arriving(cx) {
            true => arrival(("lane", index), SNAPPY, delay, window, cx),
            false => 1.,
        };
        let theme = cx.theme();
        let (tint, radius) = (theme.colors.text_primary.opacity(0.03), theme.radius.r8);
        let for_test = format!("lane-{}", lane.id);
        div()
            .id(SharedString::from(for_test.clone()))
            .debug_selector(move || for_test)
            .track_focus(&within)
            .group(LANE)
            .absolute()
            .top(px(BOARD_TOP + RISE * (1. - shown)))
            .left(lane_left(index))
            .opacity(shown.clamp(0., 1.))
            .w(px(LANE_WIDTH))
            .h(height - px(BOARD_TOP))
            .rounded(radius)
            .when(is_target, |lane| lane.bg(tint))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .opacity(lane_opacity(&lane))
                    .children(cards)
                    .children(empty)
                    .child(add),
            )
            .child(self.render_lane_header(&lane, cx))
            .into_any_element()
    }
}

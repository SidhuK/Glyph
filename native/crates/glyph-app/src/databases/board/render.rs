use gpui::{
    AnyElement, Context, IntoElement, Render, Window, div, linear_color_stop, linear_gradient,
    prelude::*, px,
};
use gpui_component::scroll::ScrollableElement as _;

use super::{
    Board,
    drag::DraggedCard,
    geometry::{LANE_PITCH, LANE_WIDTH, TRAILING, board_width, visible_lanes},
};
use crate::{
    assets::IconName,
    t,
    theme::ActiveTheme as _,
    ui::{IconButton, measured},
};

const LOAD_AHEAD: f32 = 480.;
const NEXT_SIZE: f32 = 28.;

impl Board {
    fn load_near(&self, height: gpui::Pixels, cx: &mut Context<Self>) {
        let shown = self.viewport.height - self.scroll.offset().y;
        if self.viewport.height > px(0.) && shown + px(LOAD_AHEAD) >= height {
            let collections = self.collections.clone();
            cx.defer(move |cx| {
                collections.update(cx, |collections, cx| collections.load_more(cx));
            });
        }
    }

    fn render_next(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.can_scroll_next() {
            return None;
        }
        let theme = cx.theme();
        let colors = theme.colors;
        let button = IconButton::new("next-lane", IconName::ArrowRight01Icon)
            .round()
            .size(px(NEXT_SIZE))
            .icon_size(theme.scale.icon.md)
            .hint(t!("collections.board.scrollNext"))
            .on_click(cx.listener(|board, _, window, cx| board.scroll_next(window, cx)));
        Some(
            div()
                .absolute()
                .top(px(10.))
                .right(px((TRAILING - NEXT_SIZE) / 2.))
                .occlude()
                .rounded_full()
                .border_1()
                .border_color(colors.border_default)
                .bg(colors.bg_primary)
                .child(button)
                .into_any_element(),
        )
    }

    fn render_edge(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let canvas = cx.theme().colors.bg_primary;
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .right_0()
            .w(px(TRAILING))
            .bg(linear_gradient(
                90.,
                linear_color_stop(canvas.opacity(0.), 0.),
                linear_color_stop(canvas, (LANE_PITCH - LANE_WIDTH) / TRAILING),
            ))
    }
}

impl Render for Board {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.sync(window, cx) {
            return div().into_any_element();
        }
        self.follow_carry(window, cx);
        let has_groups = self.active().is_some_and(|active| active.group.is_some());
        if !has_groups {
            return self.render_no_groups(cx);
        }
        let tallest = self.lanes.iter().map(|lane| lane.stack.height());
        let tallest = tallest.fold(px(0.), gpui::Pixels::max);
        let height = tallest.max(self.viewport.height);
        self.load_near(tallest, cx);
        let look = self.look(cx);
        self.covers.update(cx, |covers, cx| covers.trim(window, cx));
        let shown = visible_lanes(
            self.lanes.len(),
            -self.scroll.offset().x,
            self.viewport.width,
        );
        let lanes: Vec<_> = shown
            .map(|lane| self.render_lane(lane, height, &look, window, cx))
            .collect();
        div()
            .id("database-board")
            .track_focus(&self.carry.focus)
            .on_key_down(cx.listener(Self::carry_key))
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .bg(cx.theme().colors.bg_primary)
            .on_drag_move::<DraggedCard>(cx.listener(Self::drag_over))
            .on_drop(cx.listener(|board, dragged: &DraggedCard, _, cx| {
                board.drop_card(dragged, cx);
            }))
            .child(measured(
                self.viewport,
                |board: &mut Self, size| board.viewport = size,
                cx,
            ))
            .child(
                div()
                    .id("board-lanes")
                    .size_full()
                    .overflow_scroll()
                    .restrict_scroll_to_axis()
                    .track_scroll(&self.scroll)
                    .child(
                        div()
                            .relative()
                            .w(board_width(self.lanes.len()))
                            .h(height)
                            .children(lanes),
                    ),
            )
            .child(self.render_edge(cx))
            .children(self.render_next(cx))
            .vertical_scrollbar(&self.scroll)
            .horizontal_scrollbar(&self.scroll)
            .into_any_element()
    }
}

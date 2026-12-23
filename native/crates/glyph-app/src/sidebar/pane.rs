use gpui::{Animation, AnimationExt as _, AnyElement, ElementId, IntoElement, div, prelude::*, px};

use super::edge_fade::FADE_HEIGHT;
use crate::theme::motion::{Curve, SPRING_BOUNCY};

const ENTER_OFFSET: f32 = 10.;

pub(super) fn list_pane(
    id: impl Into<ElementId>,
    rows: impl IntoIterator<Item = AnyElement>,
) -> impl IntoElement {
    div()
        .id(id)
        .relative()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .gap(px(2.))
        .pt(px(4.))
        .pb(px(FADE_HEIGHT))
        .px(px(8.))
        .children(rows)
        .with_animation(
            "pane-enter",
            Animation::new(SPRING_BOUNCY),
            |pane, progress| {
                pane.top(px(
                    ENTER_OFFSET * (1. - Curve::SpringBouncy.sample(progress))
                ))
            },
        )
}

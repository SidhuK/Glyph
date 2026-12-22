use std::ops::Range;

use gpui::{
    App, ElementId, IntoElement, UniformListScrollHandle, Window, div, prelude::*, uniform_list,
};
use gpui_component::scroll::ScrollableElement as _;

pub fn virtual_rows<R: IntoElement>(
    id: impl Into<ElementId>,
    count: usize,
    scroll: &UniformListScrollHandle,
    render: impl Fn(Range<usize>, &mut Window, &mut App) -> Vec<R> + 'static,
) -> impl IntoElement {
    div()
        .relative()
        .size_full()
        .min_h_0()
        .child(
            uniform_list(id, count, render)
                .size_full()
                .track_scroll(scroll),
        )
        .vertical_scrollbar(scroll)
}

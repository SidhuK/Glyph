use std::ops::Range;

use gpui::{
    Along as _, App, Axis, BoxShadow, Context, ElementId, FocusHandle, InteractiveElement,
    ListState, Pixels, ScrollHandle, Styled as _, Subscription, Window, px,
};

use crate::theme::{ActiveTheme as _, color::fade, ring};

const RING_WIDTH: f32 = 2.;
const RING_PERCENT: f32 = 42.;
const INNER_RING_WIDTH: f32 = 1.5;
const INNER_RING_PERCENT: f32 = 55.;

pub trait FocusRing: InteractiveElement {
    fn focus_ring(self, cx: &App) -> Self {
        let color = fade(cx.theme().colors.interactive_accent, RING_PERCENT);
        self.focus_visible(move |mut style| {
            style.box_shadow = Some(vec![ring(RING_WIDTH, color)]);
            style
        })
    }

    fn revealing_focus_ring(self, cx: &App) -> Self {
        let ring = keyboard_ring(cx);
        self.focus_visible(move |style| {
            let mut style = style.opacity(1.);
            style.box_shadow = Some(vec![ring]);
            style
        })
    }

    fn inner_focus_ring(self, cx: &App) -> Self {
        let ring = keyboard_ring(cx);
        self.focus_visible(move |mut style| {
            style.box_shadow = Some(vec![ring]);
            style
        })
    }
}

pub fn keyboard_ring(cx: &App) -> BoxShadow {
    let color = fade(cx.theme().colors.interactive_accent, INNER_RING_PERCENT);
    ring(INNER_RING_WIDTH, color).inset()
}

pub fn shows_focus(focus: &FocusHandle, window: &Window) -> bool {
    window.last_input_was_keyboard() && focus.is_focused(window)
}

impl<T: InteractiveElement> FocusRing for T {}

struct FollowedFocus {
    handle: FocusHandle,
    _follow: Subscription,
}

pub fn followed_focus<V: 'static>(
    id: impl Into<ElementId>,
    window: &mut Window,
    cx: &mut Context<V>,
    follow: impl Fn(&mut V, &mut Window, &mut Context<V>) + Clone + 'static,
) -> FocusHandle {
    let view = cx.entity().downgrade();
    let state = window.use_keyed_state(id, cx, move |window, cx| {
        let handle = cx.focus_handle();
        let followed = cx.on_focus_in(&handle, window, move |_, window, cx| {
            if !window.last_input_was_keyboard() {
                return;
            }
            let (view, follow) = (view.clone(), follow.clone());
            window.defer(cx, move |window, cx| {
                if let Some(view) = view.upgrade() {
                    view.update(cx, |view, cx| follow(view, window, cx));
                }
            });
        });
        FollowedFocus {
            handle,
            _follow: followed,
        }
    });
    state.read(cx).handle.clone()
}

pub fn show_span(scroll: &ScrollHandle, axis: Axis, span: Range<Pixels>) {
    let offset = scroll.offset();
    let scrolled = -offset.along(axis);
    let room = scroll.bounds().size.along(axis);
    let shown = scrolled.min(span.start).max(span.end - room);
    let most = scroll.max_offset().along(axis);
    let shown = shown.clamp(px(0.), most.max(px(0.)));
    scroll.set_offset(offset.apply_along(axis, |_| -shown));
}

pub fn show_item(list: &ListState, index: usize) {
    if index + 1 < list.item_count() {
        list.scroll_to_reveal_item(index + 1);
    }
    list.scroll_to_reveal_item(index.saturating_sub(1));
}

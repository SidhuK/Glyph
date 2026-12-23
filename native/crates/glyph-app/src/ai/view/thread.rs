use gpui::{
    AnyElement, Context, FollowMode, IntoElement, ListAlignment, ListState, Window, div,
    linear_color_stop, linear_gradient, list, prelude::*, px, relative,
};
use gpui_component::scroll::ScrollableElement as _;

use super::AssistantView;
use crate::{
    assets::IconName,
    t,
    theme::{ActiveTheme as _, ring},
    ui::{FocusRing as _, Hinted as _, HoverFill, HoverFilled as _, Icon},
};

const OVERDRAW: f32 = 400.;
const FAR_FROM_END: f32 = 120.;
const JUMP_ABOVE: f32 = 12.;
const JUMP_SIZE: f32 = 32.;
const TOP_FADE: f32 = 12.;

pub struct Thread {
    rows: ListState,
}

impl Thread {
    pub fn new(count: usize) -> Self {
        let rows = ListState::new(count, ListAlignment::Top, px(OVERDRAW));
        rows.set_follow_mode(FollowMode::Tail);
        Self { rows }
    }

    pub fn show_end(&self) {
        self.rows.set_follow_mode(FollowMode::Tail);
    }

    fn follow(&self, count: usize) {
        let known = self.rows.item_count();
        if count < known {
            self.rows.splice(count..known, 0);
        } else if count > known {
            self.rows.splice(known..known, count - known);
        }
        if count > 0 {
            self.rows.remeasure_items(count - 1..count);
        }
    }

    fn is_far_from_end(&self) -> bool {
        let below =
            self.rows.max_offset_for_scrollbar().y + self.rows.scroll_px_offset_for_scrollbar().y;
        below > px(FAR_FROM_END)
    }
}

impl AssistantView {
    pub(super) fn follow_thread(&mut self, cx: &mut Context<Self>) {
        let count = self.assistant.read(cx).conversation().messages().len();
        self.thread.follow(count);
        cx.notify();
    }

    pub(super) fn thread(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let count = self.assistant.read(cx).conversation().messages().len();
        if self.thread.rows.item_count() != count {
            self.thread.follow(count);
        }
        let background = cx.theme().colors.bg_primary;
        let rows = list(
            self.thread.rows.clone(),
            cx.processor(move |view, index, window, cx| view.row(index, count, window, cx)),
        );
        div()
            .id("assistant-thread")
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(rows.size_full())
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(TOP_FADE))
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(background, 0.),
                        linear_color_stop(background.opacity(0.), 1.),
                    )),
            )
            .vertical_scrollbar(&self.thread.rows)
            .children(self.jump_to_end(window, cx))
    }

    fn row(
        &mut self,
        index: usize,
        count: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let message = self.message(index, window, cx);
        let margin = self.margin(window);
        let above = if index == 0 { margin } else { px(8.) };
        let row = self
            .column(window)
            .when(message.is_some(), |row| row.pt(above))
            .when(index + 1 == count, |row| row.pb(margin))
            .children(message);
        div()
            .flex()
            .flex_col()
            .w_full()
            .child(row)
            .into_any_element()
    }

    fn jump_to_end(
        &self,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if !self.thread.is_far_from_end() {
            return None;
        }
        let theme = cx.theme();
        let colors = theme.colors;
        let mut shadow = theme.floating_shadow();
        shadow[0] = ring(0.5, colors.border_strong);
        let button = div()
            .id("assistant-latest")
            .debug_selector(|| "assistant-latest".into())
            .flex()
            .size(px(JUMP_SIZE))
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(colors.bg_primary)
            .text_color(colors.text_secondary)
            .shadow(shadow)
            .cursor_pointer()
            .hover_fill(HoverFill::new(colors.bg_hover, px(JUMP_SIZE)))
            .child(Icon::new(IconName::ArrowDown).size(theme.scale.icon.md))
            .hinted(t!("ai.panel.scrollToLatest"))
            .role(gpui::Role::Button)
            .tab_index(0)
            .focus_ring(cx)
            .on_click(cx.listener(|view, _, _, cx| {
                view.thread.show_end();
                cx.notify();
            }));
        Some(
            div()
                .absolute()
                .bottom(px(JUMP_ABOVE))
                .left(relative(0.5))
                .ml(px(-JUMP_SIZE / 2.))
                .child(button),
        )
    }
}

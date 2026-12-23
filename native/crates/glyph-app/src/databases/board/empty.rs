use gpui::{AnyElement, Context, FontWeight, IntoElement, div, prelude::*, px};

use super::Board;
use crate::{
    t,
    theme::ActiveTheme as _,
    ui::{Button, ButtonSize, ButtonVariant},
};

impl Board {
    pub(super) fn render_no_groups(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (colors, text) = (theme.colors, theme.scale.text);
        let open = Button::new(
            "open-view-settings",
            t!("collections.board.openViewSettings"),
        )
        .variant(ButtonVariant::Quiet)
        .size(ButtonSize::Small)
        .on_click(cx.listener(|board, _, _, cx| {
            board
                .toolbar
                .update(cx, |toolbar, cx| toolbar.set_open(true, cx));
        }));
        div()
            .flex()
            .flex_1()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .p(px(24.))
            .text_center()
            .rounded(theme.radius.lg)
            .border_1()
            .border_dashed()
            .border_color(colors.border_light)
            .child(
                div()
                    .text_size(text.md)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text_primary)
                    .child(t!("collections.board.emptyTitle")),
            )
            .child(
                div()
                    .text_size(text.sm)
                    .text_color(colors.text_secondary)
                    .child(t!("collections.board.emptyText")),
            )
            .child(open)
            .into_any_element()
    }
}

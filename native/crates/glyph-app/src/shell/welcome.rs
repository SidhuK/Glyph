use glyph_core::api::SpaceEntry;
use gpui::{Context, FontWeight, IntoElement, ObjectFit, div, img, prelude::*, px};

use super::{Shell, choose_space, empty_state::APP_TAGLINE};
use crate::{
    commands::APP_NAME,
    theme::ActiveTheme as _,
    ui::{FocusRing as _, WindowDrag as _},
};

const ICON_SIZE: f32 = 48.;
const BODY_WIDTH: f32 = 480.;
const BUSY_OPACITY: f32 = 0.5;

impl Shell {
    pub(super) fn render_welcome(
        &self,
        opening: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        let scale = theme.scale;
        let text = scale.text;
        let label = if opening { "Opening..." } else { "Open Folder" };
        let button = div()
            .id("open-folder")
            .flex()
            .h(px(32.))
            .min_w(px(160.))
            .px(px(20.))
            .items_center()
            .justify_center()
            .rounded(theme.radius.md)
            .bg(colors.interactive_accent)
            .text_color(colors.text_inverse)
            .text_size(text.sm)
            .font_weight(FontWeight::MEDIUM)
            .child(label)
            .focus_ring(cx)
            .keeps_window_still()
            .map(|button| {
                if opening {
                    return button.opacity(BUSY_OPACITY);
                }
                button
                    .cursor_pointer()
                    .hover(move |style| style.bg(colors.interactive_accent_hover))
                    .on_click(|_, window, cx| choose_space(SpaceEntry::Open, window, cx))
            });
        div()
            .id("welcome")
            .drags_window()
            .flex()
            .flex_1()
            .h_full()
            .items_center()
            .justify_center()
            .p(px(24.))
            .bg(colors.bg_primary)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .max_w(px(BODY_WIDTH))
                    .text_center()
                    .text_color(colors.text_secondary)
                    .child(
                        img("images/glyph-app-icon-96.png")
                            .size(px(ICON_SIZE))
                            .mb(px(16.))
                            .object_fit(ObjectFit::Contain),
                    )
                    .child(
                        div()
                            .text_size(text.xl3)
                            .line_height(scale.leading(text.xl3, 1.15))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.text_primary)
                            .child(APP_NAME),
                    )
                    .child(
                        div()
                            .mt(px(8.))
                            .mb(px(16.))
                            .text_size(text.md)
                            .line_height(scale.leading(text.md, 1.15))
                            .child(APP_TAGLINE),
                    )
                    .child(
                        div()
                            .mb(px(32.))
                            .text_size(text.base)
                            .line_height(scale.leading(text.base, 1.5))
                            .child("Open your current notes folder or create a new workspace."),
                    )
                    .child(button)
                    .child(
                        div()
                            .mt(px(20.))
                            .text_size(text.xs)
                            .font_weight(FontWeight::MEDIUM)
                            .child("Plain Markdown. Local files."),
                    ),
            )
    }
}

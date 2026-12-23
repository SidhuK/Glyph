use std::time::Duration;

use glyph_core::api::SpaceEntry;
use gpui::{Context, FontWeight, IntoElement, Role, Window, div, prelude::*, px};

use super::{Shell, choose_space};
use crate::{
    commands::APP_NAME,
    t,
    theme::{ActiveTheme as _, motion::WELCOME},
    ui::{FocusRing as _, HoverFill, HoverFilled as _, Named as _, WindowDrag as _, arrival},
};

const BODY_WIDTH: f32 = 480.;
const BUSY_OPACITY: f32 = 0.5;

impl Shell {
    pub(super) fn render_welcome(
        &self,
        opening: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let shown = arrival("welcome", WELCOME, Duration::ZERO, window, cx);
        let theme = cx.theme();
        let colors = theme.colors;
        let scale = theme.scale;
        let text = scale.text;
        let label = match opening {
            true => t!("welcome.opening"),
            false => t!("welcome.openFolder"),
        };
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
            .named(Role::Button, label.clone())
            .when(!opening, |button| {
                let hover = HoverFill::new(colors.interactive_accent_hover, theme.radius.md);
                button.hover_fill(hover.resting(Some(colors.interactive_accent)))
            })
            .child(label)
            .focus_ring(cx)
            .keeps_window_still()
            .map(|button| {
                if opening {
                    return button.opacity(BUSY_OPACITY);
                }
                button
                    .tab_index(0)
                    .cursor_pointer()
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
                    .opacity(shown.min(1.))
                    .text_center()
                    .text_color(colors.text_secondary)
                    .child(self.bloom.clone())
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
                            .child(t!("welcome.tagline")),
                    )
                    .child(
                        div()
                            .mb(px(32.))
                            .text_size(text.base)
                            .line_height(scale.leading(text.base, 1.5))
                            .child(t!("welcome.intro")),
                    )
                    .child(button)
                    .child(
                        div()
                            .mt(px(20.))
                            .text_size(text.xs)
                            .font_weight(FontWeight::MEDIUM)
                            .child(t!("welcome.promise")),
                    ),
            )
    }
}

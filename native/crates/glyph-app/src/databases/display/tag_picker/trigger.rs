use gpui::{App, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px};

use crate::{
    assets::IconName,
    theme::{
        ActiveTheme as _,
        color::{fade, mix},
    },
    ui::{FocusRing as _, Icon, Selectable},
};

#[derive(IntoElement)]
pub struct Trigger {
    pub label: SharedString,
    pub detail: SharedString,
    pub is_open: bool,
}

impl Selectable for Trigger {
    fn selected(mut self, selected: bool) -> Self {
        self.is_open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.is_open
    }
}

impl RenderOnce for Trigger {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors;
        div()
            .id("tag-picker-trigger")
            .flex()
            .w_full()
            .items_center()
            .gap(px(9.))
            .py(px(7.))
            .px(px(10.))
            .rounded(theme.radius.md + px(1.))
            .border_1()
            .border_color(fade(colors.border_default, 78.))
            .bg(mix(colors.bg_primary, 92., colors.bg_secondary))
            .hover(move |style| {
                style
                    .bg(colors.bg_hover)
                    .border_color(colors.border_default)
            })
            .tab_index(0)
            .inner_focus_ring(cx)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .size(theme.scale.icon.xl3)
                    .items_center()
                    .justify_center()
                    .rounded(theme.radius.md)
                    .bg(fade(colors.bg_secondary, 76.))
                    .text_color(colors.text_secondary)
                    .child(Icon::new(IconName::Hash).size(theme.scale.icon.sm)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        div()
                            .truncate()
                            .text_size(theme.scale.text.base)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.text_primary)
                            .child(self.label),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_color(colors.text_tertiary)
                            .child(self.detail),
                    ),
            )
    }
}

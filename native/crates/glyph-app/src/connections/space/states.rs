use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px};

use super::view::SpaceView;
use crate::{
    assets::IconName,
    t,
    theme::ActiveTheme as _,
    ui::{Button, Icon, Spinner},
};

const ICON_BOX: f32 = 36.;
const BODY_WIDTH: f32 = 380.;
const ERROR_WIDTH: f32 = 448.;

impl SpaceView {
    pub(super) fn waiting(&self, label: SharedString, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .text_size(theme.scale.text.sm)
            .text_color(theme.colors.text_secondary)
            .child(Spinner::new("connections-loading").size(theme.scale.icon.sm))
            .child(label)
            .into_any_element()
    }

    pub(super) fn failed(&self, error: SharedString, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let data = self.data.clone();
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p(px(24.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(12.))
                    .max_w(px(ERROR_WIDTH))
                    .text_center()
                    .text_size(theme.scale.text.sm)
                    .text_color(theme.colors.text_secondary)
                    .child(t!("connections.loadFailed", error = error))
                    .child(
                        Button::new("retry-connections", t!("connections.retry"))
                            .icon(IconName::Refresh01Icon)
                            .on_click(move |_, window, cx| {
                                data.update(cx, |data, cx| data.retry(window, cx));
                            }),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn empty(&self, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let colors = theme.colors;
        div()
            .debug_selector(|| "connections-empty".into())
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .px(px(24.))
            .pb(px(40.))
            .text_center()
            .child(
                div()
                    .flex()
                    .size(px(ICON_BOX))
                    .items_center()
                    .justify_center()
                    .mb(px(4.))
                    .rounded(theme.radius.lg)
                    .bg(colors.bg_hover)
                    .child(
                        Icon::new(IconName::ChartRelationshipIcon)
                            .size(theme.scale.icon.lg)
                            .color(colors.text_secondary),
                    ),
            )
            .child(
                div()
                    .text_size(theme.scale.text.md)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text_primary)
                    .child(t!("connections.emptyTitle")),
            )
            .child(
                div()
                    .max_w(px(BODY_WIDTH))
                    .text_size(theme.scale.text.sm)
                    .text_color(colors.text_secondary)
                    .child(t!("connections.emptyBody")),
            )
            .into_any_element()
    }

    pub(super) fn unconnected(&self, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .text_size(theme.scale.text.sm)
            .text_color(theme.colors.text_secondary)
            .child(t!("connections.noConnected"))
            .into_any_element()
    }
}

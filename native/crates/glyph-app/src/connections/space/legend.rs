use gpui::{AnyElement, Context, Div, Hsla, SharedString, div, prelude::*, px};

use super::view::{SpaceView, percent};
use crate::{
    assets::IconName,
    t,
    theme::ActiveTheme as _,
    ui::{IconButton, tabular},
};

const EDGE: f32 = 14.;
const HEIGHT: f32 = 30.;
const ZOOM_WIDTH: f32 = 124.;
const LEGEND_GAP: f32 = 12.;
const DOT: f32 = 7.;
const PERCENT_WIDTH: f32 = 40.;

fn bar(cx: &Context<SpaceView>) -> Div {
    let theme = cx.theme();
    div()
        .absolute()
        .bottom(px(EDGE))
        .flex()
        .items_center()
        .h(px(HEIGHT))
        .rounded(theme.radius.lg)
        .bg(theme.colors.floating_surface_bg)
        .shadow(theme.floating_shadow())
        .text_size(theme.scale.text.xs)
        .occlude()
}

impl SpaceView {
    fn legend_items(&self, cx: &Context<Self>) -> Vec<(Hsla, SharedString)> {
        let colors = cx.theme().colors;
        if self.is_path_mode() {
            return vec![(colors.interactive_accent, t!("connections.legend.onPath"))];
        }
        let graph = self.graph(cx);
        let has_selected = self.view.read(cx).selected().is_some();
        let has_unlinked = graph.nodes.iter().any(|node| !node.is_linked);
        let selected = (colors.interactive_accent, t!("connections.legend.selected"));
        let linked = (colors.text_secondary, t!("connections.legend.linked"));
        let unlinked = (colors.text_tertiary, t!("connections.legend.noLinks"));
        [
            has_selected.then_some(selected),
            Some(linked),
            has_unlinked.then_some(unlinked),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    pub(super) fn legend(&self, cx: &Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let hint = if self.is_path_mode() {
            Some(t!("connections.legend.escToExit"))
        } else {
            let is_free = self.view.read(cx).selected().is_none();
            is_free.then(|| t!("connections.legend.clickHint"))
        };
        let items = self.legend_items(cx).into_iter().map(|(color, label)| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(6.))
                .child(div().size(px(DOT)).rounded_full().bg(color))
                .child(label)
        });
        let legend = bar(cx)
            .debug_selector(|| "connections-legend".into())
            .max_w_full()
            .overflow_hidden()
            .gap(px(LEGEND_GAP))
            .px(px(12.))
            .text_color(colors.text_secondary)
            .whitespace_nowrap()
            .children(items)
            .children(hint.map(|hint| {
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(colors.text_tertiary)
                    .child(hint)
            }));
        div()
            .absolute()
            .left(px(EDGE))
            .right(px(EDGE + ZOOM_WIDTH + LEGEND_GAP))
            .bottom_0()
            .flex()
            .child(legend)
            .into_any_element()
    }

    pub(super) fn zoom_controls(&self, disabled: bool, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let ink = match disabled {
            true => colors.text_tertiary,
            false => colors.text_secondary,
        };
        let button = |id: &'static str, icon, label| {
            IconButton::new(id, icon)
                .size(px(24.))
                .icon_size(theme.scale.icon.sm)
                .color(ink)
                .disabled(disabled)
                .hint(label)
        };
        let (out, closer, fit) = (self.view.clone(), self.view.clone(), self.view.clone());
        bar(cx)
            .right(px(EDGE))
            .gap(px(1.))
            .px(px(3.))
            .child(
                button(
                    "zoom-out",
                    IconName::MinusSignIcon,
                    t!("connections.zoomOut"),
                )
                .on_click(move |_, _, cx| out.update(cx, |view, cx| view.zoom(false, cx))),
            )
            .child(
                div()
                    .w(px(PERCENT_WIDTH))
                    .text_center()
                    .text_color(colors.text_tertiary)
                    .font_features(tabular())
                    .child(percent(self.view.read(cx).percent())),
            )
            .child(
                button("zoom-in", IconName::PlusSignIcon, t!("connections.zoomIn"))
                    .on_click(move |_, _, cx| closer.update(cx, |view, cx| view.zoom(true, cx))),
            )
            .child(
                button(
                    "zoom-fit",
                    IconName::CenterFocusIcon,
                    t!("connections.zoomFit"),
                )
                .on_click(move |_, _, cx| fit.update(cx, |view, cx| view.fit(cx))),
            )
            .into_any_element()
    }
}

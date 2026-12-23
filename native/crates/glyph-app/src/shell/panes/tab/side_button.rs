use gpui::{IntoElement, Role, SharedString, Window, div, prelude::*, px};

use super::{TAB_HEIGHT, Tab};
use crate::{
    assets::IconName,
    t,
    theme::{
        ActiveTheme as _,
        motion::{Curve, SPRING_SNAPPY},
    },
    ui::{FocusRing as _, Hinted as _, Icon, animate, hovering},
};

const BUTTON: f32 = 18.;
const PIN: f32 = 14.;
const PIN_OPACITY: f32 = 0.82;
const SMALLEST: f32 = 0.25;

fn morphing(icon: IconName, shown: f32) -> impl IntoElement {
    let scale = SMALLEST + (1. - SMALLEST) * shown;
    div()
        .absolute()
        .opacity(shown.clamp(0., 1.))
        .child(Icon::new(icon).size(px(PIN)).scale(scale))
}

impl Tab {
    pub(super) fn side_button(
        &self,
        label: &SharedString,
        revealed: f32,
        window: &mut Window,
        cx: &mut gpui::App,
    ) -> impl IntoElement + use<> {
        let id = self.tab.id;
        let key = SharedString::from(format!("tab-action-{id:?}"));
        let hover = hovering(key.clone(), window, cx);
        let unpins = animate(
            (gpui::ElementId::from(key), "unpins"),
            if hover.shown > 0. { 1. } else { 0. },
            (SPRING_SNAPPY, Curve::SpringSmooth),
            window,
            cx,
        );
        let colors = cx.theme().colors;
        let navigation = self.context.navigation.clone();
        let button = div()
            .id("tab-action")
            .absolute()
            .left(px(6.))
            .top(px((TAB_HEIGHT - BUTTON) / 2.))
            .flex()
            .size(px(BUTTON))
            .items_center()
            .justify_center()
            .rounded_full()
            .role(Role::Button)
            .tab_index(0)
            .revealing_focus_ring(cx)
            .child(hover.marker());
        if self.tab.is_pinned {
            return button
                .opacity(PIN_OPACITY + (1. - PIN_OPACITY) * hover.shown)
                .text_color(hover.ink(colors.text_secondary, colors.text_primary))
                .child(morphing(IconName::PinIcon, 1. - unpins))
                .child(morphing(IconName::PinOffIcon, unpins))
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    navigation.update(cx, |navigation, cx| {
                        navigation.change(cx, |tabs| tabs.toggle_pinned(id));
                    });
                })
                .hinted(t!("tabs.unpinNamed", label = label));
        }
        let context = self.context.clone();
        button
            .opacity(revealed)
            .child(
                div()
                    .flex()
                    .size(px(10.))
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(colors.text_primary)
                    .child(
                        Icon::new(IconName::Cancel01Icon)
                            .size(px(6.))
                            .color(colors.bg_primary),
                    ),
            )
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                context.close_tab(id, window, cx);
            })
            .hinted(t!("tabs.closeNamed", label = label))
    }
}

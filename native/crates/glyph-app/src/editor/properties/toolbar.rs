use gpui::{Context, FontWeight, Window, div, hsla, point, prelude::*, px};

use super::panel::{PanelView, PropertiesPanel};
use crate::{
    assets::IconName,
    t,
    theme::{ActiveTheme as _, Appearance, color::mix},
    ui::{Hinted as _, Icon},
};

impl PropertiesPanel {
    fn show(&mut self, view: PanelView, window: &mut Window, cx: &mut Context<Self>) {
        if self.view == view || (view == PanelView::List && !self.can_list()) {
            return;
        }
        self.finish(true, window, cx);
        self.keep_raw(cx);
        self.raw = None;
        self.view = view;
        cx.notify();
    }

    fn pill(
        &self,
        view: PanelView,
        icon: IconName,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        let active = self.view == view;
        let disabled = view == PanelView::List && !self.can_list();
        let ground = match theme.appearance {
            Appearance::Dark => mix(colors.text_primary, 16., colors.bg_primary),
            Appearance::Light => colors.bg_primary,
        };
        let label = match view {
            PanelView::List => t!("editor:properties.listView"),
            PanelView::Raw => t!("editor:properties.rawView"),
        };
        div()
            .id(match view {
                PanelView::List => "properties-list",
                PanelView::Raw => "properties-raw",
            })
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(px(26.))
            .h(px(22.))
            .rounded(theme.radius.md - px(2.))
            .text_color(if active {
                colors.text_primary
            } else {
                colors.text_tertiary
            })
            .when(active, |pill| {
                pill.bg(ground).shadow(vec![
                    crate::theme::ring(0.5, colors.border_default),
                    gpui::BoxShadow {
                        color: hsla(0., 0., 0., 0.08),
                        offset: point(px(0.), px(1.)),
                        blur_radius: px(2.),
                        spread_radius: px(0.),
                        inset: false,
                    },
                ])
            })
            .when(disabled, |pill| pill.opacity(0.5))
            .when(!disabled, |pill| {
                pill.cursor_pointer()
                    .hover(|style| style.text_color(colors.text_primary))
            })
            .child(Icon::new(icon).size(theme.scale.icon.sm))
            .hinted(label)
            .on_click(cx.listener(move |panel, _, window, cx| panel.show(view, window, cx)))
    }

    pub(super) fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme().clone();
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .min_h(theme.scale.text.base * 2.)
            .child(
                div()
                    .text_size(theme.scale.text.xs2)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.colors.text_secondary)
                    .child(t!("editor:properties.label")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .p(px(2.))
                    .rounded(theme.radius.md)
                    .bg(theme.colors.bg_hover)
                    .child(self.pill(PanelView::List, IconName::LeftToRightListBulletIcon, cx))
                    .child(self.pill(PanelView::Raw, IconName::SourceCodeIcon, cx)),
            )
    }
}

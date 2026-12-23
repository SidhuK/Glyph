use gpui::{BoxShadow, Context, FontWeight, Window, div, hsla, point, prelude::*, px};

use super::panel::{PanelView, PropertiesPanel};
use crate::{
    assets::IconName,
    t,
    theme::{ActiveTheme as _, Appearance, Theme, color::mix, motion::GENTLE, ring},
    ui::{FocusRing as _, Hinted as _, Icon, Pill, PillTrack, hovering},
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
        track: &PillTrack,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let hover = hovering(("properties-view", view as usize), window, cx);
        let theme = cx.theme();
        let colors = theme.colors;
        let active = self.view == view;
        let disabled = view == PanelView::List && !self.can_list();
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
            .relative()
            .text_color(match active {
                true => colors.text_primary,
                false => hover.ink(colors.text_tertiary, colors.text_primary),
            })
            .when(active, |pill| pill.child(track.mark()))
            .when(disabled, |pill| pill.opacity(0.5))
            .when(!disabled, |pill| {
                pill.cursor_pointer()
                    .tab_index(0)
                    .rounded(theme.radius.sm)
                    .inner_focus_ring(cx)
                    .child(hover.marker())
            })
            .child(Icon::new(icon).size(theme.scale.icon.sm))
            .hinted(label)
            .on_click(cx.listener(move |panel, _, window, cx| panel.show(view, window, cx)))
    }

    pub(super) fn toolbar(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme().clone();
        let track = PillTrack::default();
        let list = self.pill(
            PanelView::List,
            IconName::LeftToRightListBulletIcon,
            &track,
            window,
            cx,
        );
        let raw = self.pill(PanelView::Raw, IconName::SourceCodeIcon, &track, window, cx);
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
                    .relative()
                    .flex()
                    .items_center()
                    .p(px(2.))
                    .rounded(theme.radius.md)
                    .bg(theme.colors.bg_hover)
                    .child(track.pill(active_pill(&theme)))
                    .child(list)
                    .child(raw),
            )
    }
}

fn active_pill(theme: &Theme) -> Pill {
    let colors = theme.colors;
    let ground = match theme.appearance {
        Appearance::Dark => mix(colors.text_primary, 16., colors.bg_primary),
        Appearance::Light => colors.bg_primary,
    };
    Pill::new(ground, theme.radius.md - px(2.), GENTLE).shadow(vec![
        ring(0.5, colors.border_default),
        BoxShadow {
            color: hsla(0., 0., 0., 0.08),
            offset: point(px(0.), px(1.)),
            blur_radius: px(2.),
            spread_radius: px(0.),
            inset: false,
        },
    ])
}

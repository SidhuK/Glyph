use std::rc::Rc;

use gpui::{
    App, BoxShadow, ElementId, FontWeight, IntoElement, RenderOnce, Role, SharedString, Window,
    div, point, prelude::*, px,
};

use super::{FocusRing as _, Named as _, animate};
use crate::theme::{
    ActiveTheme as _, Theme,
    color::{fade, mix},
    motion::{Curve, SPRING_SNAPPY},
};

const DISABLED_OPACITY: f32 = 0.55;
const INSET: f32 = 2.;

type ToggleHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    checked: bool,
    label: Option<SharedString>,
    name: Option<SharedString>,
    size: (f32, f32),
    disabled: bool,
    on_change: ToggleHandler,
}

impl Switch {
    pub fn new(
        id: impl Into<ElementId>,
        checked: bool,
        on_change: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            checked,
            label: None,
            name: None,
            size: (44., 24.),
            disabled: false,
            on_change: Rc::new(on_change),
        }
    }

    pub fn small(mut self) -> Self {
        self.size = (36., 20.);
        self
    }

    pub fn slim(mut self) -> Self {
        self.size = (34., 20.);
        self
    }

    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

fn thumb_shadow(theme: &Theme) -> Vec<BoxShadow> {
    let black = |percent: f32| gpui::black().opacity(percent / 100.);
    vec![
        crate::theme::ring(0.5, black(12.)),
        BoxShadow {
            color: black(if theme.is_dark() { 24. } else { 18. }),
            offset: point(px(0.), px(1.)),
            blur_radius: px(1.),
            spread_radius: px(0.),
            inset: false,
        },
    ]
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let on = if self.checked { 1. } else { 0. };
        let progress = animate(
            format!("switch-{:?}", self.id),
            on,
            (SPRING_SNAPPY, Curve::SpringSmooth),
            window,
            cx,
        );
        let theme = cx.theme();
        let colors = &theme.colors;
        let (width, height) = self.size;
        let thumb = height - INSET * 2.;
        let travel = width - height;
        let off_track = fade(colors.text_primary, if theme.is_dark() { 22. } else { 26. });
        let (thumb_off, thumb_on) = if theme.is_dark() {
            (
                mix(colors.text_primary, 62., colors.bg_primary),
                colors.bg_primary,
            )
        } else {
            (gpui::white(), gpui::white())
        };
        let checked = self.checked;
        let handler = self.on_change;
        div()
            .id(self.id)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .child(
                div()
                    .relative()
                    .flex_none()
                    .w(px(width))
                    .h(px(height))
                    .rounded(px(height / 2.))
                    .bg(mix(
                        colors.accent_color,
                        progress.clamp(0., 1.) * 100.,
                        off_track,
                    ))
                    .when(!checked, |track| {
                        track.child(
                            div()
                                .absolute()
                                .inset_0()
                                .rounded(px(height / 2.))
                                .border_1()
                                .border_color(colors.border_strong),
                        )
                    })
                    .child(
                        div()
                            .absolute()
                            .top(px(INSET))
                            .left(px(INSET + travel * progress))
                            .size(px(thumb))
                            .rounded(px(thumb / 2.))
                            .bg(if checked { thumb_on } else { thumb_off })
                            .shadow(thumb_shadow(theme)),
                    ),
            )
            .role(Role::Switch)
            .switched(checked)
            .when_some(self.name.or(self.label.clone()), |switch, name| {
                switch.aria_label(name)
            })
            .children(self.label.map(|label| {
                div()
                    .text_size(theme.scale.text.base)
                    .font_weight(FontWeight::MEDIUM)
                    .child(label)
            }))
            .map(|switch| {
                if self.disabled {
                    return switch.opacity(DISABLED_OPACITY);
                }
                switch
                    .tab_index(0)
                    .rounded(px(height / 2.))
                    .focus_ring(cx)
                    .on_click(move |_, window, cx| handler(!checked, window, cx))
            })
    }
}

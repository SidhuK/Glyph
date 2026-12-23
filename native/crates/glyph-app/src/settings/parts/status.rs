use gpui::{App, FontWeight, SharedString, div, prelude::*, px};

use crate::{
    assets::IconName,
    theme::{
        ActiveTheme as _,
        color::{fade, mix},
    },
    ui::Icon,
};

const ICON: f32 = 14.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::settings) enum StatusTone {
    Success,
    Neutral,
    Warning,
}

impl StatusTone {
    const fn icon(self) -> IconName {
        match self {
            Self::Success => IconName::CheckmarkCircle02Icon,
            Self::Neutral => IconName::InformationCircleIcon,
            Self::Warning => IconName::AlertCircleIcon,
        }
    }
}

pub(in crate::settings) fn status_pill(
    tone: StatusTone,
    label: impl Into<SharedString>,
    cx: &App,
) -> gpui::Div {
    let theme = cx.theme();
    let colors = theme.colors;
    let (fill, ink) = match tone {
        StatusTone::Success => (
            colors.status_success_bg,
            mix(colors.status_success_fg, 82., colors.text_primary),
        ),
        StatusTone::Neutral => (colors.bg_active, colors.text_secondary),
        StatusTone::Warning => (
            fade(colors.status_warning_fg, 14.),
            mix(colors.status_warning_fg, 82., colors.text_primary),
        ),
    };
    div()
        .flex()
        .flex_none()
        .h(px(24.))
        .items_center()
        .gap(px(5.))
        .pl(px(6.))
        .pr(px(9.))
        .rounded_full()
        .bg(fill)
        .text_color(ink)
        .text_size(theme.scale.text.sm)
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .child(Icon::new(tone.icon()).size(px(ICON)).color(ink))
        .child(label.into())
}

pub(in crate::settings) fn value_text(
    icon: IconName,
    value: impl Into<SharedString>,
    cx: &App,
) -> gpui::Div {
    let theme = cx.theme();
    div()
        .flex()
        .min_w_0()
        .max_w_full()
        .gap(px(8.))
        .child(
            div().flex().flex_none().h(px(20.)).items_center().child(
                Icon::new(icon)
                    .size(theme.scale.icon.md)
                    .color(theme.colors.text_tertiary),
            ),
        )
        .child(
            div()
                .min_w_0()
                .text_size(theme.scale.text.sm)
                .text_color(theme.colors.text_secondary)
                .line_height(px(20.))
                .child(value.into()),
        )
}

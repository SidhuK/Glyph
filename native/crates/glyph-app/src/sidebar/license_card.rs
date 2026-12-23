use glyph_core::api::LicenseMode;
use gpui::{
    AnyElement, App, BoxShadow, Div, FontWeight, Hsla, IntoElement, Role, SharedString, Stateful,
    div, linear_color_stop, linear_gradient, point, prelude::*, px, relative, white,
};

use crate::{
    commands::{Command, RunCommand},
    licensing::{License, is_trial_urgent, trial_remaining},
    t,
    theme::{
        ActiveTheme as _, Theme,
        color::{fade, mix},
    },
    ui::{FocusRing as _, Hint, Hinted as _, HoverFill, HoverFilled as _, Named as _},
};

fn action(label: SharedString, fill: (Hsla, Hsla), cx: &App) -> Stateful<Div> {
    let theme = cx.theme();
    div()
        .id("license-action")
        .flex()
        .flex_none()
        .h(px(28.))
        .px(px(10.))
        .items_center()
        .justify_center()
        .rounded(theme.radius.md)
        .text_size(theme.scale.text.sm)
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .named(Role::Button, label.clone())
        .bg(fill.0)
        .hover_fill(HoverFill::new(fill.1, theme.radius.md).resting(Some(fill.0)))
        .child(label)
        .tab_index(0)
        .inner_focus_ring(cx)
        .on_click(|_, _, cx| License::buy(cx))
}

fn card_shadow(theme: &Theme) -> Vec<BoxShadow> {
    let shadow = |color, y: f32, blur: f32, inset| BoxShadow {
        color,
        offset: point(px(0.), px(y)),
        blur_radius: px(blur / 2.),
        spread_radius: px(0.),
        inset,
    };
    vec![
        shadow(fade(white(), 56.), 1., 0., true),
        shadow(fade(theme.colors.text_primary, 16.), 10., 26., false),
    ]
}

fn community(cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let colors = theme.colors;
    let scale = theme.scale;
    let text = scale.text;
    let accent = colors.interactive_accent;
    div()
        .flex()
        .flex_col()
        .flex_none()
        .gap(px(12.))
        .mx(px(8.))
        .mt(px(8.))
        .mb(px(12.))
        .p(px(14.))
        .border_1()
        .border_color(mix(accent, 42., colors.border_light))
        .rounded(theme.radius.lg + px(2.))
        .bg(linear_gradient(
            180.,
            linear_color_stop(mix(accent, 14., colors.bg_primary), 0.),
            linear_color_stop(mix(accent, 6., colors.bg_secondary), 1.),
        ))
        .shadow(card_shadow(theme))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(7.))
                .child(
                    div()
                        .text_size(text.sm)
                        .line_height(scale.leading(text.sm, 1.2))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(colors.text_primary)
                        .child(t!("license.communityTitle")),
                )
                .child(
                    div()
                        .text_size(text.sm)
                        .line_height(scale.leading(text.sm, 1.25))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text_tertiary)
                        .child(t!("license.communityThanks")),
                )
                .child(
                    div()
                        .text_size(text.xs)
                        .line_height(scale.leading(text.xs, 1.42))
                        .text_color(colors.text_secondary)
                        .child(t!("license.communitySupport")),
                )
                .child(
                    div()
                        .pt(px(8.))
                        .border_t_1()
                        .border_color(fade(colors.border_light, 75.))
                        .text_size(text.xs)
                        .line_height(scale.leading(text.xs, 1.3))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(colors.text_tertiary)
                        .child(t!("license.communityUpdates")),
                ),
        )
        .child(
            action(
                t!("license.buyOfficial"),
                (accent, colors.interactive_accent_hover),
                cx,
            )
            .w_full()
            .text_color(colors.text_inverse),
        )
}

fn trial(seconds: Option<u64>, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let colors = theme.colors;
    let ink = if is_trial_urgent(seconds) {
        colors.status_warning_fg
    } else {
        colors.text_tertiary
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .mx(px(8.))
        .mb(px(8.))
        .pt(px(8.))
        .pl(px(8.))
        .pr(px(4.))
        .border_t_1()
        .border_color(colors.border_light)
        .child(
            div()
                .id("license-info")
                .flex()
                .flex_1()
                .min_w_0()
                .min_h(px(28.))
                .items_center()
                .gap(px(6.))
                .cursor_pointer()
                .child(
                    div()
                        .text_size(theme.scale.text.sm)
                        .line_height(relative(1.2))
                        .font_weight(FontWeight::MEDIUM)
                        .child(t!("license.trial")),
                )
                .child(
                    div()
                        .text_size(theme.scale.text.xs)
                        .line_height(relative(1.2))
                        .text_color(ink)
                        .child(trial_remaining(seconds)),
                )
                .role(Role::Button)
                .tab_index(0)
                .inner_focus_ring(cx)
                .hinted(Hint::new(t!("license.manage")))
                .on_click(|_, window, cx| {
                    window.dispatch_action(Box::new(RunCommand(Command::OpenLicenseSettings)), cx)
                }),
        )
        .child(
            action(
                t!("license.upgrade"),
                (colors.bg_primary, colors.bg_hover),
                cx,
            )
            .border_1()
            .border_color(colors.border_default),
        )
}

pub(super) fn license_card(cx: &App) -> Option<AnyElement> {
    let status = License::status(cx)?;
    match status.mode {
        LicenseMode::CommunityBuild => Some(community(cx).into_any_element()),
        LicenseMode::TrialActive => {
            Some(trial(status.trial_remaining_seconds, cx).into_any_element())
        }
        LicenseMode::Licensed | LicenseMode::TrialExpired => None,
    }
}

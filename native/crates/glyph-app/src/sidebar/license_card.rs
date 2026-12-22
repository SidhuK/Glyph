use gpui::{
    App, BoxShadow, FontWeight, IntoElement, SharedString, Stateful, Div, div, linear_color_stop,
    linear_gradient, point, prelude::*, px, relative, white,
};

use super::Sidebar;
use crate::{
    commands::{Command, RunCommand},
    shell::{LicenseNotice, ShellSettings},
    theme::{
        ActiveTheme as _, Theme,
        color::{fade, mix},
    },
    ui::FocusRing as _,
};

fn action(label: &'static str, url: SharedString, cx: &App) -> Stateful<Div> {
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
        .child(label)
        .focus_ring(cx)
        .on_click(move |_, _, cx| cx.open_url(&url))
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

fn community(url: SharedString, cx: &App) -> impl IntoElement + use<> {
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
                        .child("Community Build"),
                )
                .child(
                    div()
                        .text_size(text.sm)
                        .line_height(scale.leading(text.sm, 1.25))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text_tertiary)
                        .child("Thanks for downloading and building Glyph yourself."),
                )
                .child(
                    div()
                        .text_size(text.xs)
                        .line_height(scale.leading(text.xs, 1.42))
                        .text_color(colors.text_secondary)
                        .child(concat!(
                            "Support the project with the official license to get automatic ",
                            "updates and the official build."
                        )),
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
                        .child("Community builds do not include automatic updates."),
                ),
        )
        .child(
            action("Buy Official License", url, cx)
                .w_full()
                .bg(accent)
                .text_color(colors.text_inverse)
                .hover(move |style| style.bg(colors.interactive_accent_hover)),
        )
}

fn trial(url: SharedString, remaining: SharedString, urgent: bool, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let colors = theme.colors;
    let ink = if urgent { colors.status_warning_fg } else { colors.text_tertiary };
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
                        .child("Trial"),
                )
                .child(
                    div()
                        .text_size(theme.scale.text.xs)
                        .line_height(relative(1.2))
                        .text_color(ink)
                        .child(remaining),
                )
                .on_click(|_, window, cx| {
                    window.dispatch_action(Box::new(RunCommand(Command::OpenLicenseSettings)), cx)
                }),
        )
        .child(
            action("Upgrade", url, cx)
                .border_1()
                .border_color(colors.border_default)
                .bg(colors.bg_primary)
                .hover(move |style| style.bg(colors.bg_hover)),
        )
}

impl Sidebar {
    pub(super) fn render_license(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        Some(match ShellSettings::get(cx).license.clone()? {
            LicenseNotice::Community { purchase_url } => {
                community(purchase_url, cx).into_any_element()
            }
            LicenseNotice::Trial {
                purchase_url,
                remaining,
                urgent,
            } => trial(purchase_url, remaining, urgent, cx).into_any_element(),
        })
    }
}

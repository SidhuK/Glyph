use glyph_core::api::LicenseMode;
use gpui::{
    AppContext as _, Context, Entity, FocusHandle, Focusable, FontWeight, IntoElement, Render,
    SharedString, Subscription, Window, div, linear_color_stop, linear_gradient, prelude::*, px,
};

use super::{Activation, License, trial_remaining};
use crate::{
    commands::LOCKED_CONTEXT,
    t,
    theme::{
        ActiveTheme as _,
        color::{fade, mix},
    },
    ui::{Button, ButtonSize, ButtonVariant, FocusRing as _, Named as _, TextField},
    updates::Updater,
};

const PANEL_WIDTH: f32 = 640.;

pub struct LockScreen {
    activation: Entity<Activation>,
    _changes: Subscription,
}

impl LockScreen {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let activation = cx.new(|cx| Activation::new(window, cx));
        Self {
            _changes: cx.observe(&activation, |_, _, cx| cx.notify()),
            activation,
        }
    }

    fn trial_ended(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let status = License::status(cx)?;
        let theme = cx.theme();
        let colors = theme.colors;
        (status.mode == LicenseMode::TrialExpired).then(|| {
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .mt(px(18.))
                .child(
                    div()
                        .px(px(10.))
                        .py(px(4.))
                        .rounded_full()
                        .bg(fade(colors.color_red_500, 16.))
                        .text_size(theme.scale.text.xs)
                        .text_color(colors.color_red_500)
                        .child(t!("license.lock.trialEnded")),
                )
                .child(
                    div()
                        .text_size(theme.scale.text.sm)
                        .text_color(colors.text_secondary)
                        .child(trial_remaining(status.trial_remaining_seconds)),
                )
        })
    }

    fn actions(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let is_working = self.activation.read(cx).is_working();
        let activation = self.activation.clone();
        let label = if is_working {
            t!("settings.general:license.activate.verifying")
        } else {
            t!("license.lock.activate")
        };
        let update = Updater::ready_version(cx).map(|version| {
            Button::new(
                "install-update",
                t!(
                    "settings.general:about.updates.appUpdates.installVersion",
                    version = version
                ),
            )
            .variant(ButtonVariant::Quiet)
            .size(ButtonSize::Large)
            .on_click(|_, window, cx| Updater::install(window, cx))
        });
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(10.))
            .mt(px(18.))
            .children(update)
            .child(
                Button::new("activate-license", label)
                    .size(ButtonSize::Large)
                    .disabled(is_working)
                    .on_click(move |_, window, cx| {
                        activation.update(cx, |activation, cx| activation.activate(window, cx));
                    }),
            )
            .child(
                Button::new("buy-license", t!("license.lock.buy"))
                    .variant(ButtonVariant::Quiet)
                    .size(ButtonSize::Large)
                    .on_click(|_, _, cx| License::buy(cx)),
            )
    }

    fn links(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let (size, ink) = (theme.scale.text.sm, theme.colors.text_secondary);
        let link = |id: &'static str, label: SharedString| {
            div()
                .id(id)
                .text_size(size)
                .text_color(ink)
                .underline()
                .cursor_pointer()
                .tab_index(0)
                .inner_focus_ring(cx)
                .named_button(label.clone())
                .child(label)
        };
        let support = License::status(cx).is_some().then(|| {
            link("license-support", t!("license.lock.support"))
                .on_click(|_, _, cx| License::open_support(cx))
        });
        div()
            .flex()
            .flex_wrap()
            .gap(px(14.))
            .mt(px(14.))
            .child(
                link("retry-license", t!("license.lock.retry"))
                    .on_click(|_, _, cx| License::refresh(cx)),
            )
            .children(support)
    }
}

impl Focusable for LockScreen {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.activation.read(cx).key().focus_handle(cx)
    }
}

impl Render for LockScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let text = theme.scale.text;
        let activation = self.activation.read(cx);
        let errors = [activation.error(), License::get(cx).error()];
        let errors = errors.into_iter().flatten().map(|error| {
            div()
                .mt(px(12.))
                .px(px(12.))
                .py(px(9.))
                .rounded(theme.radius.md)
                .bg(colors.status_danger_bg)
                .text_size(text.sm)
                .text_color(colors.status_danger_fg)
                .child(error)
        });
        let surface = mix(colors.bg_primary, 96., colors.bg_secondary);
        div()
            .id("license-lock")
            .key_context(LOCKED_CONTEXT)
            .occlude()
            .flex()
            .size_full()
            .items_center()
            .justify_center()
            .px(px(20.))
            .py(px(32.))
            .bg(surface)
            .bg(linear_gradient(
                135.,
                linear_color_stop(mix(colors.interactive_accent, 7., surface), 0.),
                linear_color_stop(surface, 0.4),
            ))
            .child(
                div()
                    .w_full()
                    .max_w(px(PANEL_WIDTH))
                    .p(px(28.))
                    .rounded(theme.radius.xl3)
                    .border_1()
                    .border_color(fade(colors.border_default, 58.))
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(fade(colors.bg_secondary, 74.), 0.),
                        linear_color_stop(mix(colors.bg_primary, 92., colors.bg_secondary), 1.),
                    ))
                    .shadow_xl()
                    .child(
                        div()
                            .mb(px(10.))
                            .text_size(text.xs)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.text_secondary)
                            .child(t!("license.lock.eyebrow")),
                    )
                    .child(
                        div()
                            .text_size(text.xl3)
                            .line_height(theme.scale.leading(text.xl3, 1.05))
                            .font_weight(FontWeight::BOLD)
                            .child(t!("license.lock.title")),
                    )
                    .child(
                        div()
                            .mt(px(12.))
                            .text_size(text.base)
                            .line_height(theme.scale.leading(text.base, 1.6))
                            .text_color(colors.text_secondary)
                            .child(t!("license.lock.body")),
                    )
                    .children(self.trial_ended(cx))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .mt(px(24.))
                            .text_size(text.sm)
                            .child(t!("settings.general:license.licenseKey"))
                            .child(TextField::new(activation.key())),
                    )
                    .children(errors)
                    .child(self.actions(cx))
                    .child(self.links(cx)),
            )
    }
}

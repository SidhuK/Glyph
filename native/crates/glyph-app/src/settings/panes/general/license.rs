use chrono::{DateTime, Local, Utc};
use glyph_core::{
    api::{LicenseMode, LicenseStatus},
    dates::{DateDisplayFormat, format_clock_12h, format_date},
};
use gpui::{App, Entity, SharedString, Window, div, prelude::*, px};

use crate::{
    licensing::{Activation, License, trial_remaining},
    settings::{
        pane::Pane,
        parts::{
            Section, SettingsButton, SettingsRow, Tone, error_notice, success_notice, text_box,
        },
    },
    t,
    theme::ActiveTheme as _,
};

fn text(key: &str) -> SharedString {
    t!(&format!("settings.general:license.{key}"))
}

fn activated_on(millis: u64, format: DateDisplayFormat) -> Option<SharedString> {
    let time = DateTime::<Utc>::from_timestamp_millis(i64::try_from(millis).ok()?)?;
    let time = time.with_timezone(&Local);
    let date = format_date(time.date_naive(), format);
    Some(format!("{date}, {}", format_clock_12h(time)).into())
}

fn value(value: SharedString, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    div()
        .text_size(theme.scale.text.sm)
        .text_color(theme.colors.text_secondary)
        .child(value)
}

fn state_rows(status: &LicenseStatus, pane: &Pane, cx: &App) -> Vec<SettingsRow> {
    match status.mode {
        LicenseMode::TrialActive | LicenseMode::TrialExpired => {
            let remaining = trial_remaining(status.trial_remaining_seconds);
            vec![
                pane.row("general-trial-status", text("trialStatus.label"), cx)
                    .help(text("trialStatus.description"))
                    .control(value(remaining, cx)),
            ]
        }
        LicenseMode::Licensed => {
            let format = pane.settings(cx).ui.date_display_format;
            let activated = status.activated_at_ms;
            let activated = activated.and_then(|millis| activated_on(millis, format));
            let key = status.license_key_masked.clone();
            let key = key.map_or_else(|| text("storedLocally"), SharedString::from);
            vec![
                pane.row("general-activated", text("activated"), cx)
                    .control(value(activated.unwrap_or_default(), cx)),
                pane.row("general-license-key", text("licenseKey"), cx)
                    .control(value(key, cx)),
            ]
        }
        LicenseMode::CommunityBuild => {
            let buy = SettingsButton::new("buy-license", text("buyOfficial"), |_, cx| {
                License::buy(cx);
            });
            vec![
                pane.row("general-official-build", text("officialBuild.label"), cx)
                    .help(text("officialBuild.description"))
                    .control(buy),
            ]
        }
    }
}

fn activate(
    activation: &Entity<Activation>,
    pane: &Pane,
    window: &Window,
    cx: &App,
) -> SettingsRow {
    let is_working = activation.read(cx).is_working();
    let label = if is_working {
        text("activate.verifying")
    } else {
        text("activate.action")
    };
    let activating = activation.clone();
    let key = activation.read(cx).key();
    let field = div()
        .flex()
        .w_full()
        .items_center()
        .gap(px(8.))
        .child(
            text_box(key, gpui::relative(1.), false, window, cx)
                .flex_1()
                .font_family(cx.theme().fonts.mono.clone()),
        )
        .child(
            SettingsButton::new("activate-license", label, move |window, cx| {
                activating.update(cx, |activation, cx| activation.activate(window, cx));
            })
            .tone(Tone::Primary)
            .disabled(is_working),
        )
        .child(SettingsButton::new(
            "buy-license",
            text("activate.buy"),
            |_, cx| License::buy(cx),
        ));
    pane.row("general-activate-glyph", text("activate.label"), cx)
        .help(text("activate.description"))
        .full_width()
        .control(field)
}

fn help(activation: &Entity<Activation>, can_remove: bool, pane: &Pane, cx: &App) -> SettingsRow {
    let removing = activation.clone();
    let remove = can_remove.then(|| {
        SettingsButton::new(
            "remove-activation",
            text("help.removeActivation"),
            move |window, cx| {
                removing.update(cx, |activation, cx| activation.clear(window, cx));
            },
        )
        .tone(Tone::Destructive)
        .disabled(activation.read(cx).is_working())
    });
    let support = SettingsButton::new("open-support", text("help.openSupport"), |_, cx| {
        License::open_support(cx);
    });
    pane.row("general-license-help", text("help.label"), cx)
        .help(text("help.description"))
        .control(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(support)
                .children(remove),
        )
}

pub(super) fn section(
    activation: &Entity<Activation>,
    pane: &Pane,
    window: &Window,
    cx: &App,
) -> Section {
    let status = License::status(cx);
    let state = activation.read(cx);
    let errors = [License::get(cx).error(), state.error()];
    let notices = errors
        .into_iter()
        .flatten()
        .map(|error| error_notice(error, cx))
        .chain(state.notice().map(|notice| success_notice(notice, cx)));
    let notices: Vec<_> = notices.collect();
    let notices = (!notices.is_empty()).then(|| {
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(8.))
            .children(notices)
    });
    let is_official = status.is_some_and(|status| status.is_official_build);
    let is_licensed = status.is_some_and(|status| status.mode == LicenseMode::Licensed);
    Section::new(text("sectionTitle"))
        .placed(pane.place(&["general-license"], cx))
        .maybe_element(notices)
        .rows(
            status
                .into_iter()
                .flat_map(|status| state_rows(status, pane, cx)),
        )
        .rows(is_official.then(|| activate(activation, pane, window, cx)))
        .row(help(activation, is_official && is_licensed, pane, cx))
}

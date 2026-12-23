use gpui::{App, SharedString, div, prelude::*, px};

use crate::{
    assets::IconName,
    commands::{Command, RunCommand},
    licensing::License,
    settings::{
        pane::Pane,
        parts::{Section, SettingsButton, SettingsRow, Tone},
    },
    t,
    theme::ActiveTheme as _,
    ui::Icon,
    updates::{CheckOutcome, Updater},
};

fn text(key: &str) -> SharedString {
    t!(&format!("settings.general:about.updates.{key}"))
}

fn outcome_text(outcome: CheckOutcome) -> SharedString {
    match outcome {
        CheckOutcome::UpToDate => text("upToDate"),
        CheckOutcome::Ready(version) => {
            t!("settings.general:about.updates.ready", version = version)
        }
        CheckOutcome::Failed(error) => {
            let failed = t!("settings.general:about.errors.checkFailed");
            format!("{failed} {error}").into()
        }
    }
}

fn check(pane: &Pane, cx: &App) -> SettingsRow {
    let is_checking = Updater::is_checking(cx);
    let label = if is_checking {
        text("appUpdates.checking")
    } else {
        text("appUpdates.check")
    };
    let install = Updater::ready_version(cx).map(|version| {
        let label = t!(
            "settings.general:about.updates.appUpdates.installVersion",
            version = version
        );
        SettingsButton::new("install-update", label, Updater::install)
    });
    pane.row("about-updates", text("appUpdates.label"), cx)
        .help(text("appUpdates.description"))
        .control(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    SettingsButton::new("check-for-updates", label, |_, cx| Updater::check(cx))
                        .tone(Tone::Primary)
                        .disabled(is_checking),
                )
                .children(install),
        )
}

fn alpha(pane: &Pane, cx: &App) -> SettingsRow {
    pane.toggle("about-alpha-releases", text("alpha.label"), cx)
        .help(text("alpha.description"))
}

fn hint(message: SharedString, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    div()
        .max_w(px(320.))
        .text_size(theme.scale.text.xs)
        .line_height(theme.scale.leading(theme.scale.text.xs, 1.45))
        .text_color(theme.colors.text_tertiary)
        .child(message)
}

fn status(pane: &Pane, cx: &App) -> Option<SettingsRow> {
    let outcome = Updater::outcome(cx)?;
    let row = pane.row("about-update-status", text("status.label"), cx);
    Some(
        row.help(text("status.description"))
            .control(hint(outcome_text(outcome), cx)),
    )
}

fn community_build(pane: &Pane, cx: &App) -> SettingsRow {
    let buy = SettingsButton::new(
        "buy-official-license",
        t!("settings.general:license.buyOfficial"),
        |_, cx| License::buy(cx),
    );
    pane.row("about-community-build", text("communityBuild.label"), cx)
        .help(text("communityBuild.description"))
        .control(buy.tone(Tone::Primary))
}

fn unknown_license(pane: &Pane, cx: &App) -> SettingsRow {
    pane.row("about-license-status", text("licenseStatus.label"), cx)
        .help(text("licenseStatus.description"))
        .control(hint(text("licenseStatus.unknown"), cx))
}

fn changelog(pane: &Pane, cx: &App) -> SettingsRow {
    let icon = Icon::new(IconName::ListViewIcon).size(cx.theme().scale.icon.lg);
    let view = SettingsButton::new("view-changelog", text("changelog.view"), |window, cx| {
        window.dispatch_action(Box::new(RunCommand(Command::OpenGlyphChangelog)), cx);
    });
    pane.row("about-changelog", text("changelog.label"), cx)
        .help(text("changelog.description"))
        .control(view.icon(icon))
}

pub(super) fn section(pane: &Pane, cx: &App) -> Section {
    let can_update = License::status(cx).map(|status| status.can_auto_update);
    let (description, rows) = match can_update {
        None if License::get(cx).is_loading() => ("descriptionLoading", Vec::new()),
        None => ("descriptionUnknown", vec![unknown_license(pane, cx)]),
        Some(true) => {
            let mut rows = vec![check(pane, cx), alpha(pane, cx)];
            rows.extend(status(pane, cx));
            ("descriptionAuto", rows)
        }
        Some(false) => ("descriptionManual", vec![community_build(pane, cx)]),
    };
    Section::new(text("sectionTitle"))
        .description(text(description))
        .rows(rows)
        .row(changelog(pane, cx))
}

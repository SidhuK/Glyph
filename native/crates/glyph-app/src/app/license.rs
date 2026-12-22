use glyph_core::{
    api::{LicenseMode, LicenseStatus, license_bootstrap_status},
    license::trial::TrialRemaining,
};
use gpui::{App, AppContext as _, SharedString};

use super::core;
use crate::shell::{LicenseNotice, ShellSettings};

const TRIAL_URGENT_SECONDS: u64 = 3 * 24 * 60 * 60;

fn counted(count: u64, unit: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{plural} left")
}

fn remaining_label(remaining: TrialRemaining) -> SharedString {
    match remaining {
        TrialRemaining::Expired => "Trial expired".into(),
        TrialRemaining::UnderAMinute => "Less than a minute left".into(),
        TrialRemaining::Minutes(minutes) => counted(minutes, "minute").into(),
        TrialRemaining::Hours { hours, minutes: 0 } => counted(hours, "hour").into(),
        TrialRemaining::Hours { hours, minutes } => format!("{hours}h {minutes}m left").into(),
        TrialRemaining::Days { days, hours: 0 } => counted(days, "day").into(),
        TrialRemaining::Days { days, hours } => format!("{days}d {hours}h left").into(),
    }
}

fn notice(status: LicenseStatus) -> Option<LicenseNotice> {
    let purchase_url = status.purchase_url.into();
    match status.mode {
        LicenseMode::CommunityBuild => Some(LicenseNotice::Community { purchase_url }),
        LicenseMode::TrialActive => {
            let seconds = status.trial_remaining_seconds;
            Some(LicenseNotice::Trial {
                purchase_url,
                remaining: remaining_label(TrialRemaining::from_seconds(seconds)),
                urgent: seconds.is_some_and(|seconds| seconds <= TRIAL_URGENT_SECONDS),
            })
        }
        _ => None,
    }
}

pub fn refresh_license(cx: &mut App) {
    let core = core(cx).clone();
    let status = cx.background_spawn(async move { license_bootstrap_status(&core) });
    cx.spawn(async move |cx| match status.await {
        Ok(status) => {
            cx.update(|cx| ShellSettings::update(cx, |shell| shell.license = notice(status)));
        }
        Err(error) => tracing::error!(%error, "could not read the license"),
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remaining_time_reads_like_the_old_app() {
        let label = |seconds| remaining_label(TrialRemaining::from_seconds(Some(seconds)));
        assert_eq!(label(60), "1 minute left");
        assert_eq!(label(2 * 3600), "2 hours left");
        assert_eq!(label(3 * 3600 + 120), "3h 2m left");
        assert_eq!(label(5 * 24 * 3600), "5 days left");
        assert_eq!(label(5 * 24 * 3600 + 3600), "5d 1h left");
    }
}

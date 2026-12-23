use glyph_core::license::trial::TrialRemaining;
use gpui::SharedString;

use crate::t;

const URGENT_SECONDS: u64 = 3 * 24 * 60 * 60;

pub fn is_trial_urgent(seconds: Option<u64>) -> bool {
    seconds.is_some_and(|seconds| seconds <= URGENT_SECONDS)
}

pub fn trial_remaining(seconds: Option<u64>) -> SharedString {
    match TrialRemaining::from_seconds(seconds) {
        TrialRemaining::Expired => t!("license.remaining.expired"),
        TrialRemaining::UnderAMinute => t!("license.remaining.underAMinute"),
        TrialRemaining::Minutes(minutes) => t!("license.remaining.minutes", count = minutes),
        TrialRemaining::Hours { hours, minutes: 0 } => {
            t!("license.remaining.hours", count = hours)
        }
        TrialRemaining::Hours { hours, minutes } => t!(
            "license.remaining.hoursMinutes",
            hours = hours,
            minutes = minutes
        ),
        TrialRemaining::Days { days, hours: 0 } => t!("license.remaining.days", count = days),
        TrialRemaining::Days { days, hours } => {
            t!("license.remaining.daysHours", days = days, hours = hours)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remaining_time_reads_like_the_old_app() {
        let label = |seconds| trial_remaining(Some(seconds));
        assert_eq!(label(0), "Trial expired");
        assert_eq!(label(60), "1 minute left");
        assert_eq!(label(2 * 3600), "2 hours left");
        assert_eq!(label(3 * 3600 + 120), "3h 2m left");
        assert_eq!(label(5 * 24 * 3600), "5 days left");
        assert_eq!(label(5 * 24 * 3600 + 3600), "5d 1h left");
    }
}

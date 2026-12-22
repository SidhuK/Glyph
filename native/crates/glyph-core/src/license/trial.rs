const MINUTE: u64 = 60;
const HOURS_SHOWN_BEFORE_DAYS: u64 = 48;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrialRemaining {
    Expired,
    UnderAMinute,
    Minutes(u64),
    Hours { hours: u64, minutes: u64 },
    Days { days: u64, hours: u64 },
}

impl TrialRemaining {
    pub fn from_seconds(seconds: Option<u64>) -> Self {
        let seconds = seconds.unwrap_or(0);
        if seconds == 0 {
            return Self::Expired;
        }
        if seconds < MINUTE {
            return Self::UnderAMinute;
        }
        let minutes = seconds.div_ceil(MINUTE);
        let hours = minutes / 60;
        if hours == 0 {
            Self::Minutes(minutes)
        } else if hours < HOURS_SHOWN_BEFORE_DAYS {
            Self::Hours {
                hours,
                minutes: minutes % 60,
            }
        } else {
            Self::Days {
                days: hours / 24,
                hours: hours % 24,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_largest_useful_units() {
        let remaining = |seconds| TrialRemaining::from_seconds(Some(seconds));
        assert_eq!(TrialRemaining::from_seconds(None), TrialRemaining::Expired);
        assert_eq!(remaining(59), TrialRemaining::UnderAMinute);
        assert_eq!(remaining(61), TrialRemaining::Minutes(2));
        assert_eq!(
            remaining(3_600),
            TrialRemaining::Hours {
                hours: 1,
                minutes: 0
            }
        );
        assert_eq!(
            remaining(50 * 3_600),
            TrialRemaining::Days { days: 2, hours: 2 }
        );
    }
}

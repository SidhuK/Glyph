const MINUTE_MS: i64 = 60 * 1_000;
const HOUR_MS: i64 = 60 * MINUTE_MS;
const DAY_MS: i64 = 24 * HOUR_MS;
const WEEK_MS: i64 = 7 * DAY_MS;
const MONTH_MS: i64 = 30 * DAY_MS;
const CALENDAR_DATE_THRESHOLD_MS: i64 = 3 * MONTH_MS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelativeTime {
    JustNow,
    Minutes(i64),
    Hours(i64),
    Days(i64),
    Weeks(i64),
    Months(i64),
    CalendarDate,
}

impl RelativeTime {
    pub fn english_label(self) -> Option<String> {
        Some(match self {
            Self::JustNow => "just now".to_string(),
            Self::Minutes(count) => format!("{count}m ago"),
            Self::Hours(count) => format!("{count}h ago"),
            Self::Days(count) => format!("{count}d ago"),
            Self::Weeks(count) => format!("{count}w ago"),
            Self::Months(count) => format!("{count}mo ago"),
            Self::CalendarDate => return None,
        })
    }
}

pub fn compact_relative_time(timestamp_ms: i64, now_ms: i64) -> RelativeTime {
    let elapsed = (now_ms - timestamp_ms).max(0);
    match elapsed {
        ..MINUTE_MS => RelativeTime::JustNow,
        ..HOUR_MS => RelativeTime::Minutes(elapsed / MINUTE_MS),
        ..DAY_MS => RelativeTime::Hours(elapsed / HOUR_MS),
        ..WEEK_MS => RelativeTime::Days(elapsed / DAY_MS),
        ..MONTH_MS => RelativeTime::Weeks(elapsed / WEEK_MS),
        ..CALENDAR_DATE_THRESHOLD_MS => RelativeTime::Months(elapsed / MONTH_MS),
        _ => RelativeTime::CalendarDate,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_largest_whole_unit() {
        let ago = |elapsed| compact_relative_time(0, elapsed);
        assert_eq!(ago(-5), RelativeTime::JustNow);
        assert_eq!(ago(4 * MINUTE_MS + 1), RelativeTime::Minutes(4));
        assert_eq!(ago(DAY_MS), RelativeTime::Days(1));
        assert_eq!(ago(29 * DAY_MS), RelativeTime::Weeks(4));
        assert_eq!(ago(89 * DAY_MS), RelativeTime::Months(2));
        assert_eq!(ago(90 * DAY_MS), RelativeTime::CalendarDate);
        assert_eq!(ago(2 * HOUR_MS).english_label().unwrap(), "2h ago");
    }
}

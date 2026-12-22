use crate::language::AppLanguage;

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

type UnitForms = (&'static str, &'static str);

struct RelativeWording {
    prefix: &'static str,
    suffix: &'static str,
    minutes: UnitForms,
    hours: UnitForms,
    days: UnitForms,
    weeks: UnitForms,
    months: UnitForms,
}

const fn wording(
    prefix: &'static str,
    suffix: &'static str,
    [minutes, hours, days, weeks, months]: [UnitForms; 5],
) -> RelativeWording {
    RelativeWording {
        prefix,
        suffix,
        minutes,
        hours,
        days,
        weeks,
        months,
    }
}

const fn same(unit: &'static str) -> UnitForms {
    (unit, unit)
}

fn wording_for(language: AppLanguage) -> RelativeWording {
    match language {
        AppLanguage::En => wording(
            "",
            " ago",
            [same("m"), same("h"), same("d"), same("w"), same("mo")],
        ),
        AppLanguage::Es => wording(
            "hace ",
            "",
            [
                same(" min"),
                same(" h"),
                same(" d"),
                same(" sem."),
                same(" m"),
            ],
        ),
        AppLanguage::Ja => wording(
            "",
            "前",
            [
                same("分"),
                same("時間"),
                same("日"),
                same("週間"),
                same("か月"),
            ],
        ),
        AppLanguage::De => wording(
            "vor ",
            "",
            [
                same(" m"),
                same(" Std."),
                (" Tag", " Tagen"),
                same(" Wo."),
                (" Monat", " Monaten"),
            ],
        ),
        AppLanguage::Fr => wording(
            "-",
            "",
            [
                same(" min"),
                same(" h"),
                same(" j"),
                same(" sem."),
                same(" m."),
            ],
        ),
        AppLanguage::Ko => wording(
            "",
            " 전",
            [
                same("분"),
                same("시간"),
                same("일"),
                same("주"),
                same("개월"),
            ],
        ),
        AppLanguage::PtBr => wording(
            "há ",
            "",
            [
                same(" min."),
                same(" h"),
                (" dia", " dias"),
                same(" sem."),
                (" mês", " meses"),
            ],
        ),
        AppLanguage::Pl => wording(
            "",
            " temu",
            [
                same(" min"),
                same(" g."),
                (" dzień", " dni"),
                (" tydz.", " tyg."),
                same(" mies."),
            ],
        ),
    }
}

impl RelativeTime {
    pub fn label(self, language: AppLanguage) -> Option<String> {
        let words = wording_for(language);
        let (count, (one, many)) = match self {
            Self::Minutes(count) => (count, words.minutes),
            Self::Hours(count) => (count, words.hours),
            Self::Days(count) => (count, words.days),
            Self::Weeks(count) => (count, words.weeks),
            Self::Months(count) => (count, words.months),
            Self::JustNow | Self::CalendarDate => return None,
        };
        let unit = if count == 1 { one } else { many };
        Some(format!("{}{count}{unit}{}", words.prefix, words.suffix))
    }
}

pub fn compact_relative_time(timestamp_ms: i64, now_ms: i64) -> RelativeTime {
    let elapsed = (now_ms - timestamp_ms).max(0);
    if elapsed < MINUTE_MS {
        RelativeTime::JustNow
    } else if elapsed < HOUR_MS {
        RelativeTime::Minutes(elapsed / MINUTE_MS)
    } else if elapsed < DAY_MS {
        RelativeTime::Hours(elapsed / HOUR_MS)
    } else if elapsed < WEEK_MS {
        RelativeTime::Days(elapsed / DAY_MS)
    } else if elapsed < MONTH_MS {
        RelativeTime::Weeks(elapsed / WEEK_MS)
    } else if elapsed < CALENDAR_DATE_THRESHOLD_MS {
        RelativeTime::Months(elapsed / MONTH_MS)
    } else {
        RelativeTime::CalendarDate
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
    }

    #[test]
    fn labels_follow_the_app_language() {
        let label = |time: RelativeTime, language| time.label(language).unwrap();
        assert_eq!(label(RelativeTime::Hours(2), AppLanguage::En), "2h ago");
        assert_eq!(label(RelativeTime::Days(1), AppLanguage::De), "vor 1 Tag");
        assert_eq!(
            label(RelativeTime::Weeks(3), AppLanguage::Pl),
            "3 tyg. temu"
        );
        assert_eq!(label(RelativeTime::Minutes(5), AppLanguage::Ja), "5分前");
        assert_eq!(RelativeTime::JustNow.label(AppLanguage::En), None);
    }
}

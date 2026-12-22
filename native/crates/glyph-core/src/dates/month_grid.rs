use chrono::{Datelike, Days, Months, NaiveDate, Weekday};

use crate::language::AppLanguage;
use crate::settings::SidebarCalendarLayout;

const DAYS_IN_WEEK: u64 = 7;
pub const MIDWEEK_OFFSET: u64 = 3;

pub fn week_start_for(language: AppLanguage) -> Weekday {
    match language {
        AppLanguage::De | AppLanguage::Es | AppLanguage::Fr | AppLanguage::Pl => Weekday::Mon,
        AppLanguage::En | AppLanguage::Ja | AppLanguage::Ko | AppLanguage::PtBr => Weekday::Sun,
    }
}

pub fn start_of_week(date: NaiveDate, week_start: Weekday) -> NaiveDate {
    date - Days::new(date.weekday().days_since(week_start).into())
}

pub fn end_of_week(date: NaiveDate, week_start: Weekday) -> NaiveDate {
    start_of_week(date, week_start) + Days::new(DAYS_IN_WEEK - 1)
}

pub fn start_of_month(date: NaiveDate) -> NaiveDate {
    date - Days::new(date.day0().into())
}

pub fn end_of_month(date: NaiveDate) -> NaiveDate {
    start_of_month(date) + Months::new(1) - Days::new(1)
}

pub fn visible_weeks(
    anchor: NaiveDate,
    week_start: Weekday,
    layout: SidebarCalendarLayout,
) -> Vec<[NaiveDate; 7]> {
    let (first, last) = match layout {
        SidebarCalendarLayout::Week => (anchor, anchor),
        SidebarCalendarLayout::Month => (start_of_month(anchor), end_of_month(anchor)),
    };
    let first_cell = start_of_week(first, week_start);
    (0..)
        .map(|week| first_cell + Days::new(week * DAYS_IN_WEEK))
        .take_while(|start| *start <= last)
        .map(|start| std::array::from_fn(|day| start + Days::new(day as u64)))
        .collect()
}

pub fn midweek_of(date: NaiveDate, week_start: Weekday) -> NaiveDate {
    start_of_week(date, week_start) + Days::new(MIDWEEK_OFFSET)
}

pub fn is_date_in_view(
    date: NaiveDate,
    anchor: NaiveDate,
    week_start: Weekday,
    layout: SidebarCalendarLayout,
) -> bool {
    match layout {
        SidebarCalendarLayout::Week => {
            start_of_week(date, week_start) == start_of_week(anchor, week_start)
        }
        SidebarCalendarLayout::Month => is_same_month(date, anchor),
    }
}

pub fn is_same_month(left: NaiveDate, right: NaiveDate) -> bool {
    (left.year(), left.month()) == (right.year(), right.month())
}

pub fn add_months(date: NaiveDate, count: i32) -> NaiveDate {
    if count < 0 {
        date - Months::new(count.unsigned_abs())
    } else {
        date + Months::new(count.unsigned_abs())
    }
}

pub fn add_days(date: NaiveDate, count: i64) -> NaiveDate {
    date + chrono::TimeDelta::days(count)
}

pub fn step_visible_range(
    anchor: NaiveDate,
    delta: i32,
    layout: SidebarCalendarLayout,
) -> NaiveDate {
    match layout {
        SidebarCalendarLayout::Week => add_days(anchor, i64::from(delta) * DAYS_IN_WEEK as i64),
        SidebarCalendarLayout::Month => add_months(anchor, delta),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridKey {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
}

pub fn date_for_grid_key(key: GridKey, from: NaiveDate, week_start: Weekday) -> NaiveDate {
    match key {
        GridKey::Left => add_days(from, -1),
        GridKey::Right => add_days(from, 1),
        GridKey::Up => add_days(from, -(DAYS_IN_WEEK as i64)),
        GridKey::Down => add_days(from, DAYS_IN_WEEK as i64),
        GridKey::Home => start_of_week(from, week_start),
        GridKey::End => end_of_week(from, week_start),
        GridKey::PageUp => add_months(from, -1),
        GridKey::PageDown => add_months(from, 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dates::parse_iso_date;

    fn date(text: &str) -> NaiveDate {
        parse_iso_date(text).unwrap()
    }

    #[test]
    fn a_month_covers_whole_weeks() {
        let month = SidebarCalendarLayout::Month;
        let weeks = visible_weeks(date("2026-08-23"), Weekday::Mon, month);
        assert_eq!(weeks.len(), 6);
        assert_eq!(weeks[0][0], date("2026-07-27"));
        assert_eq!(weeks[5][6], date("2026-09-06"));
        assert_eq!(
            visible_weeks(date("2026-02-10"), Weekday::Sun, month).len(),
            4
        );
        let week = visible_weeks(
            date("2026-08-23"),
            Weekday::Sun,
            SidebarCalendarLayout::Week,
        );
        assert_eq!(
            week,
            [std::array::from_fn(|day| add_days(
                date("2026-08-23"),
                day as i64
            ))]
        );
    }

    #[test]
    fn keys_move_by_day_week_and_month() {
        let from = date("2026-03-31");
        let go = |key| date_for_grid_key(key, from, Weekday::Mon);
        assert_eq!(go(GridKey::Up), date("2026-03-24"));
        assert_eq!(go(GridKey::Home), date("2026-03-30"));
        assert_eq!(go(GridKey::End), date("2026-04-05"));
        assert_eq!(go(GridKey::PageUp), date("2026-02-28"));
        assert_eq!(go(GridKey::PageDown), date("2026-04-30"));
    }
}

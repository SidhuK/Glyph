use chrono::{Datelike as _, Days, Months, NaiveDate, Weekday};

use super::natural::parse_natural_date;

const DAYS_IN_WEEK: u64 = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetKind {
    Query,
    Today,
    Tomorrow,
    NextWeek,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preset {
    pub kind: PresetKind,
    pub date: NaiveDate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickerFocus {
    Preset(usize),
    Day(NaiveDate),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PickerView {
    pub focus: PickerFocus,
    pub month: NaiveDate,
}

pub fn presets(today: NaiveDate, query: &str) -> Vec<Preset> {
    let entry =
        |kind, phrase: &str| parse_natural_date(phrase, today).map(|date| Preset { kind, date });
    [
        entry(PresetKind::Query, query),
        entry(PresetKind::Today, "today"),
        entry(PresetKind::Tomorrow, "tomorrow"),
        entry(PresetKind::NextWeek, "next week"),
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub fn is_same_month(left: NaiveDate, right: NaiveDate) -> bool {
    (left.year(), left.month()) == (right.year(), right.month())
}

pub fn week_start(date: NaiveDate, first: Weekday) -> NaiveDate {
    let back = date.weekday().days_since(first);
    date - Days::new(u64::from(back))
}

pub fn month_start(date: NaiveDate) -> NaiveDate {
    date - Days::new(u64::from(date.day0()))
}

pub fn visible_weeks(month: NaiveDate, first: Weekday) -> Vec<[NaiveDate; 7]> {
    let next_month = month_start(month) + Months::new(1);
    let mut start = week_start(month_start(month), first);
    let mut weeks = Vec::new();
    while start < next_month {
        weeks.push(std::array::from_fn(|day| start + Days::new(day as u64)));
        start = start + Days::new(DAYS_IN_WEEK);
    }
    weeks
}

pub fn shift_month(month: NaiveDate, forward: bool) -> NaiveDate {
    if forward {
        month + Months::new(1)
    } else {
        month - Months::new(1)
    }
}

fn day_for_key(key: &str, from: NaiveDate, first: Weekday) -> Option<NaiveDate> {
    Some(match key {
        "left" => from - Days::new(1),
        "right" => from + Days::new(1),
        "up" => from - Days::new(DAYS_IN_WEEK),
        "down" => from + Days::new(DAYS_IN_WEEK),
        "home" => week_start(from, first),
        "end" => week_start(from, first) + Days::new(DAYS_IN_WEEK - 1),
        "pageup" => shift_month(from, false),
        "pagedown" => shift_month(from, true),
        _ => return None,
    })
}

pub struct Navigation<'a> {
    pub presets: &'a [Preset],
    pub selected: Option<NaiveDate>,
    pub today: NaiveDate,
    pub first_weekday: Weekday,
}

impl Navigation<'_> {
    fn grid_entry(&self, month: NaiveDate) -> NaiveDate {
        self.selected
            .filter(|date| is_same_month(*date, month))
            .or(Some(self.today).filter(|date| is_same_month(*date, month)))
            .unwrap_or_else(|| month_start(month))
    }

    pub fn step(&self, key: &str, view: PickerView) -> Option<PickerView> {
        let on_day = |date: NaiveDate| PickerView {
            focus: PickerFocus::Day(date),
            month: if is_same_month(date, view.month) {
                view.month
            } else {
                date
            },
        };
        let on_preset = |index| PickerView {
            focus: PickerFocus::Preset(index),
            ..view
        };
        match (view.focus, key) {
            (PickerFocus::Preset(index), "up") => Some(on_preset(index.saturating_sub(1))),
            (PickerFocus::Preset(index), "down") if index + 1 < self.presets.len() => {
                Some(on_preset(index + 1))
            }
            (PickerFocus::Preset(_), "down") => Some(on_day(self.grid_entry(view.month))),
            (PickerFocus::Preset(_), _) => None,
            (PickerFocus::Day(date), key) => {
                let grid_start = week_start(month_start(view.month), self.first_weekday);
                if key == "up" && date < grid_start + Days::new(DAYS_IN_WEEK) {
                    return Some(on_preset(self.presets.len().saturating_sub(1)));
                }
                day_for_key(key, date, self.first_weekday).map(on_day)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    #[test]
    fn arrows_move_between_presets_and_the_grid() {
        let today = date(2026, 7, 29);
        let presets = presets(today, "");
        assert_eq!(presets.len(), 3);
        let navigation = Navigation {
            presets: &presets,
            selected: None,
            today,
            first_weekday: Weekday::Mon,
        };
        let last = PickerView {
            focus: PickerFocus::Preset(2),
            month: today,
        };
        let grid = navigation.step("down", last).unwrap();
        assert_eq!(grid.focus, PickerFocus::Day(today));
        let first_row = PickerView {
            focus: PickerFocus::Day(date(2026, 7, 1)),
            month: today,
        };
        assert_eq!(navigation.step("up", first_row), Some(last));
        let next = navigation.step("pagedown", grid).unwrap();
        assert_eq!(next.month, date(2026, 8, 29));
        assert_eq!(navigation.step("x", grid), None);
    }

    #[test]
    fn months_show_every_week_that_holds_one_of_their_days() {
        let weeks = visible_weeks(date(2026, 2, 14), Weekday::Sun);
        assert_eq!(weeks.len(), 4);
        assert_eq!(weeks[0][0], date(2026, 2, 1));
        assert_eq!(visible_weeks(date(2026, 8, 1), Weekday::Mon).len(), 6);
    }
}

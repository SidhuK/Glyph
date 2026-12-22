use chrono::{Days, NaiveDate, Weekday};

use super::natural_date::parse_natural_date;
use crate::dates::month_grid::{date_for_grid_key, is_same_month, start_of_week, GridKey};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatePresetId {
    Query,
    Today,
    Tomorrow,
    NextWeek,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DatePreset {
    pub id: DatePresetId,
    pub date: NaiveDate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatePickerFocus {
    Preset(usize),
    Day(NaiveDate),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DatePickerView {
    pub focus: DatePickerFocus,
    pub month: NaiveDate,
}

pub struct DatePickerGrid {
    pub first_day: NaiveDate,
    pub entry_day: NaiveDate,
    pub week_start: Weekday,
}

pub fn date_presets(today: NaiveDate, query: &str) -> Vec<DatePreset> {
    let next_week = start_of_week(today, Weekday::Mon) + Days::new(7);
    parse_natural_date(query, today)
        .map(|date| (DatePresetId::Query, date))
        .into_iter()
        .chain([
            (DatePresetId::Today, today),
            (DatePresetId::Tomorrow, today + Days::new(1)),
            (DatePresetId::NextWeek, next_week),
        ])
        .map(|(id, date)| DatePreset { id, date })
        .collect()
}

impl DatePickerView {
    pub fn focused_date(&self, presets: &[DatePreset]) -> Option<NaiveDate> {
        match self.focus {
            DatePickerFocus::Day(date) => Some(date),
            DatePickerFocus::Preset(index) => presets.get(index).map(|preset| preset.date),
        }
    }

    fn on_day(&self, date: NaiveDate) -> Self {
        Self {
            focus: DatePickerFocus::Day(date),
            month: if is_same_month(date, self.month) {
                self.month
            } else {
                date
            },
        }
    }

    fn on_preset(&self, index: usize) -> Self {
        Self {
            focus: DatePickerFocus::Preset(index),
            ..*self
        }
    }

    pub fn after_key(
        &self,
        key: GridKey,
        presets: &[DatePreset],
        grid: &DatePickerGrid,
    ) -> Option<Self> {
        match (self.focus, key) {
            (DatePickerFocus::Preset(index), GridKey::Up) => {
                Some(self.on_preset(index.saturating_sub(1)))
            }
            (DatePickerFocus::Preset(index), GridKey::Down) if index + 1 < presets.len() => {
                Some(self.on_preset(index + 1))
            }
            (DatePickerFocus::Preset(_), GridKey::Down) => Some(self.on_day(grid.entry_day)),
            (DatePickerFocus::Preset(_), _) => None,
            (DatePickerFocus::Day(from), GridKey::Up)
                if from < grid.first_day + Days::new(7) && !presets.is_empty() =>
            {
                Some(self.on_preset(presets.len() - 1))
            }
            (DatePickerFocus::Day(from), key) => {
                Some(self.on_day(date_for_grid_key(key, from, grid.week_start)))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dates::parse_iso_date;

    #[test]
    fn keys_walk_from_the_presets_into_the_grid_and_back() {
        let day = |text| parse_iso_date(text).unwrap();
        let today = day("2026-08-19");
        let presets = date_presets(today, "aug 30");
        assert_eq!(presets.len(), 4);
        assert_eq!(presets[0].date, day("2026-08-30"));
        assert_eq!(presets[3].date, day("2026-08-24"));
        let grid = DatePickerGrid {
            first_day: day("2026-07-27"),
            entry_day: today,
            week_start: Weekday::Mon,
        };
        let start = DatePickerView {
            focus: DatePickerFocus::Preset(3),
            month: today,
        };
        let entered = start.after_key(GridKey::Down, &presets, &grid).unwrap();
        assert_eq!(entered.focus, DatePickerFocus::Day(today));
        assert_eq!(start.after_key(GridKey::Left, &presets, &grid), None);
        let first_row = DatePickerView {
            focus: DatePickerFocus::Day(day("2026-08-01")),
            month: today,
        };
        assert_eq!(
            first_row.after_key(GridKey::Up, &presets, &grid),
            Some(start)
        );
        let next_month = entered
            .after_key(GridKey::PageDown, &presets, &grid)
            .unwrap();
        assert_eq!(next_month.month, day("2026-09-19"));
    }
}

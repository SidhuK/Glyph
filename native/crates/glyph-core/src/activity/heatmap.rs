use std::collections::HashSet;

use chrono::{Datelike, Days, NaiveDate, Weekday};

use super::days::ActivityDays;
use super::span::DaySpan;
use crate::dates::month_grid::{end_of_week, start_of_week};

const TRAILING_WEEKS: u64 = 52;
const LAST_DAY_FOR_FIRST_MONTH_LABEL: u32 = 14;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeatmapPeriod {
    TrailingYear,
    Year(i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeatmapCell {
    pub date: NaiveDate,
    pub count: usize,
    pub level: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeatmapWeek {
    pub month_start: Option<NaiveDate>,
    pub days: Vec<Option<HeatmapCell>>,
    pub level: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Heatmap {
    pub weeks: Vec<HeatmapWeek>,
    pub note_count: usize,
    pub active_days: usize,
}

impl Heatmap {
    pub fn span(&self) -> Option<DaySpan> {
        let mut cells = self
            .weeks
            .iter()
            .flat_map(|week| week.days.iter().flatten());
        let from = cells.next()?.date;
        let to = cells.next_back().map_or(from, |cell| cell.date);
        Some(DaySpan { from, to })
    }
}

struct Bounds {
    start: NaiveDate,
    end: NaiveDate,
    grid_end: NaiveDate,
}

fn bounds(period: HeatmapPeriod, today: NaiveDate, week_start: Weekday) -> Option<Bounds> {
    match period {
        HeatmapPeriod::TrailingYear => Some(Bounds {
            start: start_of_week(
                today.checked_sub_days(Days::new(7 * TRAILING_WEEKS))?,
                week_start,
            ),
            end: today,
            grid_end: end_of_week(today, week_start),
        }),
        HeatmapPeriod::Year(year) => {
            let year_end = NaiveDate::from_ymd_opt(year, 12, 31)?;
            Some(Bounds {
                start: NaiveDate::from_ymd_opt(year, 1, 1)?,
                end: year_end.min(today),
                grid_end: end_of_week(year_end, week_start),
            })
        }
    }
}

fn thresholds(mut counts: Vec<usize>) -> [usize; 3] {
    counts.retain(|count| *count > 0);
    counts.sort_unstable();
    [1, 2, 3].map(|quarter| {
        let index = counts.len().saturating_sub(1) * quarter / 4;
        counts.get(index).copied().unwrap_or(0)
    })
}

fn level(count: usize, thresholds: [usize; 3]) -> u8 {
    if count == 0 {
        return 0;
    }
    thresholds
        .iter()
        .position(|threshold| count <= *threshold)
        .map_or(4, |index| index as u8 + 1)
}

fn set_levels(heatmap: &mut Heatmap) {
    let day_thresholds = thresholds(
        heatmap
            .weeks
            .iter()
            .flat_map(|week| week.days.iter().flatten())
            .map(|cell| cell.count)
            .collect(),
    );
    let week_count = |week: &HeatmapWeek| week.days.iter().flatten().map(|cell| cell.count).sum();
    let week_thresholds = thresholds(heatmap.weeks.iter().map(week_count).collect());
    for week in &mut heatmap.weeks {
        week.level = level(week_count(week), week_thresholds);
        for cell in week.days.iter_mut().flatten() {
            cell.level = level(cell.count, day_thresholds);
        }
    }
}

pub fn activity_heatmap(
    days: &ActivityDays,
    period: HeatmapPeriod,
    today: NaiveDate,
    week_start: Weekday,
) -> Heatmap {
    let mut heatmap = Heatmap::default();
    let Some(bounds) = bounds(period, today, week_start) else {
        return heatmap;
    };
    let mut note_paths = HashSet::new();
    let mut has_cells = false;
    let first = start_of_week(bounds.start, week_start);
    for (index, date) in first
        .iter_days()
        .take_while(|date| *date <= bounds.grid_end)
        .enumerate()
    {
        if index % 7 == 0 {
            heatmap.weeks.push(HeatmapWeek::default());
        }
        let Some(week) = heatmap.weeks.last_mut() else {
            continue;
        };
        if date < bounds.start || date > bounds.end {
            week.days.push(None);
            continue;
        }
        let count = days.get(&date).map_or(0, |day| {
            note_paths.extend(day.notes.keys());
            day.notes.len()
        });
        let starts_month = date.day() == 1;
        if starts_month || (!has_cells && date.day() <= LAST_DAY_FOR_FIRST_MONTH_LABEL) {
            week.month_start = Some(date);
        }
        has_cells = true;
        heatmap.active_days += usize::from(count > 0);
        week.days.push(Some(HeatmapCell {
            date,
            count,
            level: 0,
        }));
    }
    heatmap.note_count = note_paths.len();
    set_levels(&mut heatmap);
    heatmap
}

pub fn heatmap_periods(days: &ActivityDays, today: NaiveDate) -> Vec<HeatmapPeriod> {
    let earliest = days
        .keys()
        .next()
        .map_or(today.year(), |date| date.year().min(today.year()));
    std::iter::once(HeatmapPeriod::TrailingYear)
        .chain((earliest..=today.year()).rev().map(HeatmapPeriod::Year))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::days::{activity_days, activity_item};
    use super::*;
    use crate::dates::parse_iso_date;

    fn day(text: &str) -> NaiveDate {
        parse_iso_date(text).unwrap()
    }

    #[test]
    fn a_year_pads_days_outside_it() {
        let notes = [
            activity_item("a.md", "2025-02-01", "2025-02-02"),
            activity_item("b.md", "2025-02-02", "2025-02-02"),
        ];
        let days = activity_days(&notes, None);
        let today = day("2026-08-21");
        let year = activity_heatmap(&days, HeatmapPeriod::Year(2025), today, Weekday::Mon);
        assert!(year.weeks.iter().all(|week| week.days.len() == 7));
        assert_eq!(year.weeks[0].days[..2], [None, None]);
        assert_eq!(year.weeks[0].month_start, Some(day("2025-01-01")));
        assert_eq!((year.note_count, year.active_days), (2, 2));
        let levels: Vec<u8> = year
            .weeks
            .iter()
            .flat_map(|week| week.days.iter().flatten())
            .filter(|cell| cell.count > 0)
            .map(|cell| cell.level)
            .collect();
        assert_eq!(levels, [1, 4]);
        let span = year.span().unwrap();
        assert_eq!(span.from, day("2025-01-01"));
        assert_eq!(span.to, day("2025-12-31"));
        assert_eq!(
            heatmap_periods(&days, today),
            [
                HeatmapPeriod::TrailingYear,
                HeatmapPeriod::Year(2026),
                HeatmapPeriod::Year(2025)
            ]
        );
    }

    #[test]
    fn the_trailing_year_ends_today() {
        let today = day("2026-08-21");
        let days = ActivityDays::new();
        let year = activity_heatmap(&days, HeatmapPeriod::TrailingYear, today, Weekday::Sun);
        assert_eq!(year.weeks.len(), 53);
        assert_eq!(year.span().unwrap().to, today);
        assert_eq!(year.weeks[52].days[6], None);
    }
}

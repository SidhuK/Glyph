use std::sync::Arc;

use chrono::{Days, NaiveDate, Weekday};
use glyph_core::{
    activity::{DaySpan, Heatmap, HeatmapCell, HeatmapPeriod, activity_heatmap, heatmap_periods},
    home::HomeActivity,
};

#[derive(Clone)]
pub(super) struct Year {
    pub activity: Arc<HomeActivity>,
    pub heatmap: Heatmap,
    pub periods: Vec<HeatmapPeriod>,
    pub period: HeatmapPeriod,
    pub today: NaiveDate,
    requested: HeatmapPeriod,
    week_start: Weekday,
}

impl Year {
    pub fn new(
        activity: Arc<HomeActivity>,
        requested: HeatmapPeriod,
        today: NaiveDate,
        week_start: Weekday,
    ) -> Self {
        let periods = heatmap_periods(&activity.tray_days, today);
        let period = match periods.contains(&requested) {
            true => requested,
            false => HeatmapPeriod::TrailingYear,
        };
        Self {
            heatmap: activity_heatmap(&activity.tray_days, period, today, week_start),
            activity,
            periods,
            period,
            today,
            requested,
            week_start,
        }
    }

    pub fn shows(
        &self,
        activity: &Arc<HomeActivity>,
        requested: HeatmapPeriod,
        today: NaiveDate,
        week_start: Weekday,
    ) -> bool {
        Arc::ptr_eq(&self.activity, activity)
            && (self.requested, self.today, self.week_start) == (requested, today, week_start)
    }

    pub fn cell(&self, column: usize, row: usize) -> Option<&HeatmapCell> {
        self.heatmap.weeks.get(column)?.days.get(row)?.as_ref()
    }

    pub fn column_and_row(&self, date: NaiveDate) -> Option<(usize, usize)> {
        let weeks = self.heatmap.weeks.iter().enumerate();
        weeks
            .flat_map(|(column, week)| {
                let days = week.days.iter().enumerate();
                days.map(move |(row, cell)| (column, row, cell))
            })
            .find(|(_, _, cell)| cell.as_ref().is_some_and(|cell| cell.date == date))
            .map(|(column, row, _)| (column, row))
    }

    pub fn shows_day(&self, date: NaiveDate) -> bool {
        self.heatmap.span().is_some_and(|span| span.contains(date))
    }

    pub fn has_week_in(&self, column: usize, span: DaySpan) -> bool {
        let week = self.heatmap.weeks.get(column);
        week.is_some_and(|week| {
            week.days
                .iter()
                .flatten()
                .any(|cell| span.contains(cell.date))
        })
    }

    pub fn labeled_rows(&self) -> impl Iterator<Item = (usize, NaiveDate)> + use<> {
        const LABELED: [Weekday; 3] = [Weekday::Mon, Weekday::Wed, Weekday::Fri];
        let start = self.today.week(self.week_start).first_day();
        (0..7).filter_map(move |row| {
            let date = start.checked_add_days(Days::new(row as u64))?;
            LABELED
                .contains(&chrono::Datelike::weekday(&date))
                .then_some((row, date))
        })
    }
}

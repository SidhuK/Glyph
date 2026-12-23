use std::{collections::HashMap, rc::Rc, sync::Arc};

use chrono::{Days, NaiveDate};
use glyph_core::{
    api::{TaskRecord, TaskView},
    dates::month_grid::week_start_for,
    tasks::views::{TaskRow, all_rows, done_rows, today_rows, upcoming_rows},
};
use gpui::Context;

use super::{Tasks, slot};
use crate::i18n::app_language;

pub const WEEK_DAYS: u64 = 7;

impl Tasks {
    pub(super) fn rebuild(&mut self) {
        let fetched = self.fetched[slot(self.view)].as_deref();
        let Some(fetched) = fetched else {
            self.records = Rc::default();
            self.rows = Rc::default();
            self.day_rows = Rc::default();
            return;
        };
        let records = self.held.applied_to(fetched);
        let (rows, days) = self.rows_of(&records);
        self.records = Rc::new(records);
        self.rows = Rc::new(rows);
        self.day_rows = Rc::new(days);
    }

    fn rows_of(&self, records: &[Arc<TaskRecord>]) -> (Vec<TaskRow>, HashMap<NaiveDate, usize>) {
        let today = self.today;
        let rows = match self.view {
            TaskView::Today => today_rows(records, today, self.shows_completed),
            TaskView::Upcoming => {
                let shown = self.week_start.max(today) + Days::new(WEEK_DAYS - 1);
                let upcoming = upcoming_rows(records, today, shown);
                return (upcoming.rows, upcoming.day_rows.into_iter().collect());
            }
            TaskView::All => {
                let state = &self.view_state;
                all_rows(records, &state.display, !state.filters.is_empty(), today)
            }
            TaskView::Done => done_rows(records, today, week_start_for(app_language())),
        };
        (rows, HashMap::new())
    }

    pub fn toggle_completed(&mut self, cx: &mut Context<Self>) {
        self.shows_completed = !self.shows_completed;
        self.rebuild();
        cx.notify();
    }

    pub fn show_week(&mut self, start: NaiveDate, cx: &mut Context<Self>) {
        self.week_start = start;
        self.rebuild();
        cx.notify();
    }

    pub fn open_count(&self, day: NaiveDate) -> usize {
        let day = glyph_core::dates::iso_date(day);
        self.records
            .iter()
            .filter(|record| record.is_open() && record.due.as_ref() == Some(&day))
            .count()
    }
}

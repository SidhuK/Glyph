pub mod days;
pub mod heatmap;
pub mod span;

pub use days::{activity_days, ActivityDay, ActivityDays, DayNote};
pub use heatmap::{
    activity_heatmap, heatmap_periods, Heatmap, HeatmapCell, HeatmapPeriod, HeatmapWeek,
};
pub use span::DaySpan;

use crate::index::calendar::CalendarDayActivity;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalendarDayTone {
    Daily,
    Note,
}

impl CalendarDayActivity {
    pub fn tone(&self) -> Option<CalendarDayTone> {
        if self.has_daily_note {
            Some(CalendarDayTone::Daily)
        } else if self.has_created || self.has_edited {
            Some(CalendarDayTone::Note)
        } else {
            None
        }
    }
}

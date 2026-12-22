mod moving;
mod note;
mod review;
mod tasks;

use glyph_core::{
    api::RolloverCandidate,
    dates::{iso_date, periods::daily_note_date_from_path, today},
};
use gpui::Task;

pub use moving::Target;
pub use note::move_buttons;
pub use tasks::{TaskPlace, task_at};

#[derive(Clone, Debug)]
pub struct DailyNote {
    pub folder: String,
    pub date: String,
    pub today: String,
}

impl DailyNote {
    pub fn of(path: &str, folder: Option<&str>) -> Option<Self> {
        let folder = folder?.to_owned();
        let date = daily_note_date_from_path(path, &folder)?;
        (date <= today()).then(|| Self {
            folder,
            date: iso_date(date),
            today: iso_date(today()),
        })
    }

    pub fn is_today(&self) -> bool {
        self.date == self.today
    }

    pub fn targets(&self) -> &'static [Target] {
        match self.is_today() {
            true => &[Target::Tomorrow],
            false => &[Target::Today, Target::Tomorrow],
        }
    }
}

#[derive(Default)]
pub struct Rollover {
    pub note: Option<DailyNote>,
    pub overdue: Vec<RolloverCandidate>,
    pub moving: bool,
    loading: Option<Task<()>>,
}

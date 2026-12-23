use std::{collections::HashMap, sync::Arc};

use chrono::NaiveDate;
use glyph_core::{
    Core,
    activity::CalendarDayTone,
    api::{CalendarDateNote, index_calendar_activity, index_calendar_notes_for_date},
    dates::{
        iso_date,
        month_grid::{end_of_month, is_same_month, start_of_month},
        parse_iso_date,
    },
};
use gpui::{Context, SharedString, Task};

use super::view::Calendar;

type Tones = HashMap<NaiveDate, CalendarDayTone>;
type Notes = Arc<Vec<CalendarDateNote>>;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Wanted {
    first: NaiveDate,
    last: NaiveDate,
    folder: Option<SharedString>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct WantedDay {
    day: NaiveDate,
    folder: Option<SharedString>,
}

struct Request<W> {
    wanted: W,
    _task: Task<()>,
}

#[derive(Default)]
pub struct Loaded {
    months: Option<Request<Wanted>>,
    day: Option<Request<WantedDay>>,
    tones: Tones,
    notes: Option<(NaiveDate, Result<Notes, SharedString>)>,
    error: Option<SharedString>,
}

impl Loaded {
    pub fn expire(&mut self) {
        self.months = None;
        self.day = None;
    }

    pub fn tone(&self, date: NaiveDate) -> Option<CalendarDayTone> {
        self.tones.get(&date).copied()
    }

    pub fn error(&self) -> Option<&SharedString> {
        self.error.as_ref()
    }

    pub fn notes(&self, date: NaiveDate) -> Option<&Result<Notes, SharedString>> {
        let (day, notes) = self.notes.as_ref()?;
        (*day == date).then_some(notes)
    }
}

fn read_tones(core: &Core, window: &str, wanted: Wanted) -> Result<Tones, String> {
    let folder = wanted.folder.map(String::from);
    let (first, last) = (iso_date(wanted.first), iso_date(wanted.last));
    let days = index_calendar_activity(core, window, first, last, folder)?;
    let tones = days.into_iter().filter_map(|activity| {
        let date = parse_iso_date(&activity.date)?;
        Some((date, activity.tone()?))
    });
    Ok(tones.collect())
}

impl Calendar {
    pub(super) fn load(&mut self, cx: &mut Context<Self>) {
        self.load_months(cx);
        if self.shows_summary(cx) {
            self.load_day(cx);
        }
    }

    fn load_months(&mut self, cx: &mut Context<Self>) {
        let weeks = self.weeks(cx);
        let (mut first, mut last) = (self.anchor, self.anchor);
        if let [week] = weeks.as_slice()
            && !is_same_month(week[0], week[6])
        {
            (first, last) = (week[0], week[6]);
        }
        let wanted = Wanted {
            first: start_of_month(first),
            last: end_of_month(last),
            folder: self.folder(cx),
        };
        if self.loaded.months.as_ref().map(|months| &months.wanted) == Some(&wanted) {
            return;
        }
        let asked = wanted.clone();
        let read = self
            .context
            .run(cx, move |core, window| read_tones(core, window, asked));
        let task = cx.spawn(async move |calendar, cx| {
            let read = read.await;
            let shown = calendar.update(cx, |calendar, cx| {
                match read {
                    Ok(tones) => {
                        calendar.loaded.tones = tones;
                        calendar.loaded.error = None;
                    }
                    Err(error) => calendar.loaded.error = Some(error.into()),
                }
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the calendar closed before its days were read");
            }
        });
        self.loaded.months = Some(Request {
            wanted,
            _task: task,
        });
    }

    fn load_day(&mut self, cx: &mut Context<Self>) {
        let wanted = WantedDay {
            day: self.selected,
            folder: self.folder(cx),
        };
        if self.loaded.day.as_ref().map(|day| &day.wanted) == Some(&wanted) {
            return;
        }
        let (day, folder) = (wanted.day, wanted.folder.clone().map(String::from));
        let read = self.context.run(cx, move |core, window| {
            index_calendar_notes_for_date(core, window, iso_date(day), folder)
        });
        let task = cx.spawn(async move |calendar, cx| {
            let read = read.await.map(Arc::new).map_err(SharedString::from);
            let shown = calendar.update(cx, |calendar, cx| {
                calendar.loaded.notes = Some((day, read));
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the calendar closed before its notes were read");
            }
        });
        self.loaded.day = Some(Request {
            wanted,
            _task: task,
        });
    }
}

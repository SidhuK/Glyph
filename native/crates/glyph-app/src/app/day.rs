use std::time::Duration;

use chrono::NaiveDate;
use gpui::{App, AppContext as _, Context, Entity, Global, Task};

const CHECK_EVERY: Duration = Duration::from_secs(30);

pub struct Day {
    today: NaiveDate,
    _clock: Task<()>,
}

struct ActiveDay(Entity<Day>);

impl Global for ActiveDay {}

impl Day {
    fn new(cx: &mut Context<Self>) -> Self {
        let clock = cx.spawn(async move |day, cx| {
            loop {
                cx.background_executor().timer(CHECK_EVERY).await;
                let checked = day.update(cx, |day, cx| {
                    let today = glyph_core::dates::today();
                    if day.today != today {
                        day.today = today;
                        cx.notify();
                    }
                });
                if checked.is_err() {
                    return;
                }
            }
        });
        Self {
            today: glyph_core::dates::today(),
            _clock: clock,
        }
    }

    pub fn today(&self) -> NaiveDate {
        self.today
    }
}

pub(super) fn init(cx: &mut App) {
    let day = cx.new(Day::new);
    cx.set_global(ActiveDay(day));
}

pub fn day(cx: &App) -> &Entity<Day> {
    &cx.global::<ActiveDay>().0
}

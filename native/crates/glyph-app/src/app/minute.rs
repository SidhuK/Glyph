use std::time::Duration;

use chrono::{DateTime, Local, Timelike as _};
use gpui::{App, AppContext as _, Context, Entity, Global, Task};

const MINUTE: Duration = Duration::from_secs(60);

pub struct Minute {
    now: DateTime<Local>,
    _clock: Task<()>,
}

struct ActiveMinute(Entity<Minute>);

impl Global for ActiveMinute {}

fn until_next(now: DateTime<Local>) -> Duration {
    MINUTE.saturating_sub(Duration::from_secs(u64::from(now.second() % 60)))
}

impl Minute {
    fn new(cx: &mut Context<Self>) -> Self {
        let clock = cx.spawn(async move |minute, cx| {
            loop {
                cx.background_executor()
                    .timer(until_next(Local::now()))
                    .await;
                let ticked = minute.update(cx, |minute, cx| {
                    minute.now = Local::now();
                    cx.notify();
                });
                if ticked.is_err() {
                    return;
                }
            }
        });
        Self {
            now: Local::now(),
            _clock: clock,
        }
    }

    pub fn now(&self) -> DateTime<Local> {
        self.now
    }
}

pub(super) fn init(cx: &mut App) {
    let minute = cx.new(Minute::new);
    cx.set_global(ActiveMinute(minute));
}

pub fn minute(cx: &App) -> &Entity<Minute> {
    &cx.global::<ActiveMinute>().0
}

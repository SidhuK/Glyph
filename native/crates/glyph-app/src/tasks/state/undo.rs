use std::time::{Duration, Instant};

use glyph_core::{
    api::TaskStatusKind,
    tasks::held::{HeldTask, UNDO_NOTICE, undo_changes},
};
use gpui::{Context, Task, Window};

use super::Tasks;

pub const UNDO_EXIT: Duration = Duration::from_millis(160);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UndoKind {
    Completed,
    Updated,
}

pub struct UndoNotice {
    pub id: usize,
    pub kind: UndoKind,
    pub is_leaving: bool,
    tasks: Vec<HeldTask>,
    remaining: Duration,
    since: Instant,
    expiry: Option<Task<()>>,
}

impl UndoNotice {
    pub fn remaining(&self) -> f32 {
        let running = self.expiry.is_some() && !self.is_leaving;
        let spent = match running {
            true => self.since.elapsed(),
            false => Duration::ZERO,
        };
        let left = self.remaining.saturating_sub(spent);
        left.as_secs_f32() / UNDO_NOTICE.as_secs_f32()
    }
}

#[derive(Default)]
pub struct UndoNotices {
    shown: Vec<UndoNotice>,
    next_id: usize,
    is_paused: bool,
}

impl UndoNotices {
    pub fn shown(&self) -> &[UndoNotice] {
        &self.shown
    }

    pub fn is_paused(&self) -> bool {
        self.is_paused
    }
}

impl Tasks {
    pub(super) fn show_undo(&mut self, tasks: Vec<HeldTask>, cx: &mut Context<Self>) {
        let all_done = tasks
            .iter()
            .all(|task| task.next_status == TaskStatusKind::Done);
        let kind = match all_done {
            true => UndoKind::Completed,
            false => UndoKind::Updated,
        };
        let id = self.undo.next_id;
        self.undo.next_id += 1;
        let expiry = (!self.undo.is_paused).then(|| Self::expire_after(id, UNDO_NOTICE, cx));
        self.undo.shown.insert(
            0,
            UndoNotice {
                id,
                kind,
                is_leaving: false,
                tasks,
                remaining: UNDO_NOTICE,
                since: Instant::now(),
                expiry,
            },
        );
        cx.notify();
    }

    fn expire_after(id: usize, delay: Duration, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |tasks, cx| {
            cx.background_executor().timer(delay).await;
            let left = tasks.update(cx, |tasks, cx| tasks.leave_undo(id, cx));
            if let Err(error) = left {
                tracing::debug!(%error, "the tasks closed before an undo notice ended");
            }
        })
    }

    fn leave_undo(&mut self, id: usize, cx: &mut Context<Self>) {
        let removal = cx.spawn(async move |tasks, cx| {
            cx.background_executor().timer(UNDO_EXIT).await;
            let removed = tasks.update(cx, |tasks, cx| {
                tasks.undo.shown.retain(|notice| notice.id != id);
                cx.notify();
            });
            if let Err(error) = removed {
                tracing::debug!(%error, "the tasks closed before an undo notice was removed");
            }
        });
        if let Some(notice) = self.undo.shown.iter_mut().find(|notice| notice.id == id) {
            notice.remaining = Duration::ZERO;
            notice.is_leaving = true;
            notice.expiry = Some(removal);
        }
        cx.notify();
    }

    pub fn hold_undo(&mut self, is_paused: bool, cx: &mut Context<Self>) {
        if self.undo.is_paused == is_paused {
            return;
        }
        self.undo.is_paused = is_paused;
        for notice in &mut self.undo.shown {
            match (is_paused, notice.is_leaving) {
                (_, true) => {}
                (true, false) => {
                    notice.remaining = notice.remaining.saturating_sub(notice.since.elapsed());
                    notice.expiry = None;
                }
                (false, false) => {
                    notice.since = Instant::now();
                    notice.expiry = Some(Self::expire_after(notice.id, notice.remaining, cx));
                }
            }
        }
        cx.notify();
    }

    pub fn undo_notice(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        let notice = self.undo.shown.iter().find(|notice| notice.id == id);
        if let Some(notice) = notice.filter(|notice| !notice.is_leaving) {
            let changes = undo_changes(&notice.tasks);
            self.leave_undo(id, cx);
            drop(self.write(changes, window, cx));
        }
    }
}

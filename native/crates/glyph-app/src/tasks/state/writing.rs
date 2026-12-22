use std::sync::Arc;

use futures::channel::oneshot::{Receiver, channel};
use glyph_core::{
    api::{TaskFieldEdits, TaskRecord, TaskStatusKind},
    tasks::changes::{TaskChange, TaskWriteError, TaskWriteReport, tasks_apply_changes},
};
use gpui::{App, Context, SharedString, Window};

use super::Tasks;
use crate::{t, ui::Toast};

const WRITE_ERROR: &str = "tasks-write-error";

fn show_write_error(error: &TaskWriteError, window: &mut Window, cx: &mut App) {
    tracing::error!(%error, "a task could not be written");
    let title = match error {
        TaskWriteError::Conflict => t!("tasks.conflictChanged"),
        TaskWriteError::Missing => t!("tasks.taskMissing"),
        TaskWriteError::Failed(_) => t!("tasks.writeFailed"),
    };
    let toast = Toast::error(title.clone()).key(WRITE_ERROR);
    let toast = match error {
        TaskWriteError::Failed(message) if *message != *title => {
            toast.description(SharedString::from(message.clone()))
        }
        _ => toast,
    };
    toast.show(window, cx);
}

pub(super) fn warn_index_failed(window: &mut Window, cx: &mut App) {
    Toast::warning(t!("tasks.indexFailed"))
        .description(t!("tasks.indexFailedDetail"))
        .show(window, cx);
}

impl Tasks {
    pub(super) fn write(
        &mut self,
        changes: Vec<TaskChange>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Receiver<bool> {
        let (sender, written) = channel();
        if changes.is_empty() {
            return written;
        }
        let saved = self.context.saves.flush(cx);
        let (writer, today) = (self.writer.clone(), self.today);
        cx.spawn_in(window, async move |tasks, cx| {
            let result = match saved.await {
                Ok(()) => {
                    let applied = writer.run(move |core, window| {
                        tasks_apply_changes(core, window, &changes, today)
                    });
                    applied
                        .await
                        .unwrap_or_else(|error| Err(TaskWriteError::Failed(error.to_string())))
                }
                Err(error) => Err(TaskWriteError::Failed(error)),
            };
            if sender.send(result.is_ok()).is_err() {
                tracing::debug!("nothing waits for this task change");
            }
            let shown = cx.update(|window, cx| match &result {
                Ok(TaskWriteReport { index_failed: true }) => warn_index_failed(window, cx),
                Ok(_) => {}
                Err(error) => show_write_error(error, window, cx),
            });
            let reloaded = tasks.update(cx, |tasks, cx| tasks.reload(cx));
            if let Err(error) = shown.and(reloaded) {
                tracing::debug!(%error, "the tasks closed before a change was written");
            }
        })
        .detach();
        written
    }

    pub fn set_status(
        &mut self,
        record: &Arc<TaskRecord>,
        status: TaskStatusKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match status {
            _ if status == record.status_kind => {}
            TaskStatusKind::Done if record.is_open() => self.hold(record, status, window, cx),
            _ => self.write_status(record, status, window, cx),
        }
    }

    pub fn write_status(
        &mut self,
        record: &Arc<TaskRecord>,
        status: TaskStatusKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if status != record.status_kind {
            let change = TaskChange {
                status: Some(status.marker().to_owned()),
                ..TaskChange::of(record.clone())
            };
            drop(self.write(vec![change], window, cx));
        }
    }

    pub fn set_fields(
        &mut self,
        records: &[Arc<TaskRecord>],
        fields: &TaskFieldEdits,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let changes = records.iter().map(|record| TaskChange {
            fields: Some(fields.clone()),
            ..TaskChange::of(record.clone())
        });
        drop(self.write(changes.collect(), window, cx));
    }

    pub fn set_title(
        &mut self,
        record: &Arc<TaskRecord>,
        title: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Receiver<bool> {
        let change = TaskChange {
            title: Some(title),
            ..TaskChange::of(record.clone())
        };
        self.write(vec![change], window, cx)
    }
}

use std::sync::Arc;

use futures::channel::oneshot::{Sender, channel};
use glyph_core::{
    api::{TaskRecord, TaskStatusKind},
    tasks::{
        changes::TaskChange,
        held::{COMPLETION_COLLAPSE, COMPLETION_HOLD},
        identity::TaskKey,
        records::tasks_in_notes,
    },
};
use gpui::{Context, Window};

use super::Tasks;
use crate::{t, ui::report_error};

type NoteTasks = Result<Vec<Arc<TaskRecord>>, String>;

impl Tasks {
    pub fn toggle(
        &mut self,
        record: &Arc<TaskRecord>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.hold(record, record.toggled_status(), window, cx);
    }

    pub(super) fn hold(
        &mut self,
        record: &Arc<TaskRecord>,
        next: TaskStatusKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = record.key();
        if self.held.get(&key).is_some() {
            return self.undo_held(&key, window, cx);
        }
        self.held.hold(record.clone(), next);
        let (started, start) = channel();
        self.begin(record.clone(), next, started, window, cx);
        let hold = cx.background_executor().timer(COMPLETION_HOLD);
        let leaving = key.clone();
        let task = cx.spawn(async move |tasks, cx| {
            if start.await.is_err() {
                return;
            }
            hold.await;
            let marked = tasks.update(cx, |tasks, cx| {
                tasks.held.mark_leaving(&leaving);
                cx.notify();
            });
            cx.background_executor().timer(COMPLETION_COLLAPSE).await;
            let settled = tasks.update(cx, |tasks, cx| tasks.settle(&leaving, cx));
            if let Err(error) = marked.and(settled) {
                tracing::debug!(%error, "the tasks closed before a finished task left the list");
            }
        });
        self.holds.insert(key, task);
        self.rebuild();
        cx.notify();
    }

    fn begin(
        &mut self,
        record: Arc<TaskRecord>,
        next: TaskStatusKind,
        started: Sender<()>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let closes_subtasks = next == TaskStatusKind::Done && record.subtask_total > 0;
        let saved = self.context.saves.flush(cx);
        let (writer, today) = (self.writer.clone(), self.today);
        let path = record.note_path.clone();
        let tasks = cx.entity();
        cx.spawn_in(window, async move |_, cx| {
            let note_tasks: NoteTasks = match saved.await {
                Ok(()) if closes_subtasks => {
                    let read = writer
                        .read(move |core, window| tasks_in_notes(core, window, vec![path], today));
                    read.await.unwrap_or_else(|error| Err(error.to_string()))
                }
                saved => saved.map(|()| Vec::new()),
            };
            let written = tasks.update_in(cx, |tasks, window, cx| {
                tasks.write_held(&record, next, note_tasks, window, cx)
            });
            let written = match written {
                Ok(Some(written)) => written,
                Ok(None) => return,
                Err(error) => {
                    tracing::error!(%error, "the window closed before a task was written");
                    return;
                }
            };
            if started.send(()).is_err() {
                tracing::debug!("the task was taken back while it was written");
            }
            if !matches!(written.await, Ok(true)) {
                tasks.update(cx, |tasks, cx| tasks.release(&record.key(), cx));
            }
        })
        .detach();
    }

    fn write_held(
        &mut self,
        record: &Arc<TaskRecord>,
        next: TaskStatusKind,
        note_tasks: NoteTasks,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<futures::channel::oneshot::Receiver<bool>> {
        let key = record.key();
        match note_tasks {
            Ok(note_tasks) => {
                self.held.get(&key)?;
                self.held.mark_written(&key, &note_tasks);
                let change = TaskChange {
                    status: Some(next.marker().to_owned()),
                    ..TaskChange::of(record.clone())
                };
                Some(self.write(vec![change], window, cx))
            }
            Err(error) => {
                self.release(&key, cx);
                report_error(t!("tasks.writeFailed"), &error, window, cx);
                None
            }
        }
    }

    fn release(&mut self, key: &TaskKey, cx: &mut Context<Self>) {
        self.holds.remove(key);
        self.held.release(key);
        self.rebuild();
        cx.notify();
    }

    fn settle(&mut self, key: &TaskKey, cx: &mut Context<Self>) {
        self.holds.remove(key);
        if let Some(task) = self.held.release(key) {
            self.show_undo(vec![task], cx);
        }
        self.rebuild();
        cx.notify();
    }

    fn undo_held(&mut self, key: &TaskKey, window: &mut Window, cx: &mut Context<Self>) {
        self.holds.remove(key);
        if let Some(task) = self.held.release(key) {
            drop(self.write(task.undo_changes(), window, cx));
        }
        self.rebuild();
        cx.notify();
    }

    pub(super) fn flush_holds(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.holds.clear();
        let flushed = self.held.release_all();
        if !flushed.is_empty() {
            self.show_undo(flushed, cx);
        }
    }
}

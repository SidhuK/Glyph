use std::sync::Arc;

use chrono::NaiveDate;
use futures::channel::oneshot;
use glyph_core::{
    api::{TaskRecord, TaskView, TaskWriteOutcome},
    rel_path::display_name_from_path,
    tasks::{
        create::{NewTask, TaskCreateError, TaskTarget, task_add},
        views::TaskRow,
    },
};
use gpui::{Context, SharedString, Window};

use super::{NEW_TASK, Tasks, writing::warn_index_failed};
use crate::{
    app::settings,
    shell::LineJump,
    t,
    ui::{Toast, report_error},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuickAddPlace {
    pub anchor: SharedString,
    pub due: Option<NaiveDate>,
}

pub fn card_id(record: &TaskRecord) -> SharedString {
    format!("board:{}\0{}", record.note_path, record.start).into()
}

impl Tasks {
    pub fn toggle_expanded(&mut self, id: &str, cx: &mut Context<Self>) {
        self.expanded = (!self.is_expanded(id)).then(|| id.to_owned().into());
        self.note_tasks = None;
        self.load_note_tasks(cx);
        cx.notify();
    }

    pub fn collapse(&mut self, cx: &mut Context<Self>) {
        if self.expanded.take().is_some() {
            self.note_tasks = None;
            self.note_load = None;
            cx.notify();
        }
    }

    pub fn expanded_record(&self) -> Option<&Arc<TaskRecord>> {
        let id = self.expanded.as_ref()?;
        let row = self.rows.iter().find_map(|row| match row {
            TaskRow::Task(item) if *item.id == **id => Some(&item.record),
            _ => None,
        });
        row.or_else(|| self.records.iter().find(|record| card_id(record) == *id))
    }

    pub fn open_new_task(&mut self, cx: &mut Context<Self>) {
        let place = match self.view {
            TaskView::Today => QuickAddPlace {
                anchor: TaskRow::Add { due: self.today }.id().into(),
                due: Some(self.today),
            },
            TaskView::Upcoming | TaskView::All | TaskView::Done => QuickAddPlace {
                anchor: NEW_TASK.into(),
                due: None,
            },
        };
        self.open_quick_add(place, cx);
    }

    pub fn open_quick_add(&mut self, place: QuickAddPlace, cx: &mut Context<Self>) {
        self.collapse(cx);
        self.quick_add = Some(place);
        cx.notify();
    }

    pub fn close_quick_add(&mut self, cx: &mut Context<Self>) {
        if self.quick_add.take().is_some() {
            cx.notify();
        }
    }

    pub fn target(&self, cx: &Context<Self>) -> Option<TaskTarget> {
        let has_daily_folder = settings(cx).daily_notes.folder.is_some();
        self.target
            .clone()
            .or_else(|| has_daily_folder.then_some(TaskTarget::DailyNote))
    }

    pub fn choose_target(&mut self, target: TaskTarget, cx: &mut Context<Self>) {
        self.target = Some(target);
        cx.notify();
    }

    pub fn open_in_note(&self, record: &TaskRecord, cx: &mut Context<Self>) {
        if settings(cx).ui.note_side_peek {
            return self.context.peek_or_open(record.note_path.clone(), cx);
        }
        let jump = LineJump {
            path: record.note_path.clone().into(),
            byte_offset: record.start,
        };
        self.context
            .navigation
            .update(cx, |navigation, cx| navigation.request_line(jump, cx));
    }

    pub fn create(
        &mut self,
        task: NewTask,
        target: TaskTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> oneshot::Receiver<bool> {
        let (done, added) = oneshot::channel();
        let saved = self.context.saves.flush(cx);
        let (writer, today) = (self.writer.clone(), self.today);
        cx.spawn_in(window, async move |tasks, cx| {
            let created = match saved.await {
                Ok(()) => {
                    let added = writer
                        .run(move |core, window| task_add(core, window, &target, task, today));
                    added
                        .await
                        .unwrap_or_else(|error| Err(TaskCreateError::Failed(error.to_string())))
                }
                Err(error) => Err(TaskCreateError::Failed(error)),
            };
            let is_added = created.is_ok();
            let shown = cx.update(|window, cx| match created {
                Ok(created) => {
                    if matches!(created.outcome, TaskWriteOutcome::IndexFailed { .. }) {
                        warn_index_failed(window, cx);
                    }
                    let note = display_name_from_path(&created.note_path).to_owned();
                    Toast::success(t!("tasks.quickAdd.added", note = note)).show(window, cx);
                }
                Err(TaskCreateError::NoDailyFolder) => {
                    Toast::error(t!("tasks.quickAdd.noDailyFolder")).show(window, cx);
                }
                Err(error) => report_error(t!("tasks.quickAdd.failed"), &error, window, cx),
            });
            let reloaded = tasks.update(cx, |tasks, cx| tasks.reload(cx));
            if let Err(error) = shown.and(reloaded) {
                tracing::debug!(%error, "the tasks closed before a task was added");
            }
            if done.send(is_added).is_err() {
                tracing::debug!("the new task form closed before the task was added");
            }
        })
        .detach();
        added
    }
}

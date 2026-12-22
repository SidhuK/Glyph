use std::{sync::Arc, time::Duration};

use glyph_core::{
    api::{TaskRecord, TaskView},
    tasks::{
        display::TaskLayout,
        filters::TaskFilters,
        records::{tasks_for_view, tasks_in_notes},
        view_state::{TaskViewState, task_view_state_save},
    },
};
use gpui::{AppContext as _, Context, SharedString, Window};

use super::{Records, Tasks, slot};
use crate::{t, ui::report_error};

const REFRESH_DELAY: Duration = Duration::from_millis(80);

impl Tasks {
    pub fn show_view(&mut self, view: TaskView, window: &mut Window, cx: &mut Context<Self>) {
        self.flush_holds(window, cx);
        self.collapse(cx);
        self.close_quick_add(cx);
        self.view = view;
        self.error = None;
        self.rebuild();
        self.reload(cx);
        cx.notify();
    }

    pub fn includes_done(&self) -> bool {
        match self.view {
            TaskView::Today | TaskView::Upcoming => false,
            TaskView::Done => true,
            TaskView::All => {
                let state = &self.view_state;
                state.display.include_done
                    || state.display.layout == TaskLayout::Board
                    || state
                        .filters
                        .statuses
                        .iter()
                        .any(|status| !status.is_open())
            }
        }
    }

    pub fn change_view_state(
        &mut self,
        change: impl FnOnce(&mut TaskViewState),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let before = self.view_state.clone();
        change(&mut self.view_state);
        if before == self.view_state {
            return;
        }
        let (space, state) = (self.context.space.clone(), self.view_state.clone());
        let saved = self
            .writer
            .run(move |core, _| task_view_state_save(core, &space, &state));
        self.context.finish(
            cx.background_spawn(async move {
                saved.await.unwrap_or_else(|error| Err(error.to_string()))
            }),
            window,
            cx,
            |_, saved, window, cx| {
                if let Err(error) = saved {
                    report_error(t!("tasks.viewStateSaveFailed"), &error, window, cx);
                }
            },
        );
        self.rebuild();
        self.reload(cx);
        cx.notify();
    }

    pub(super) fn refresh_soon(&mut self, cx: &mut Context<Self>) {
        self.refresh = Some(cx.spawn(async move |tasks, cx| {
            cx.background_executor().timer(REFRESH_DELAY).await;
            let refreshed = tasks.update(cx, |tasks, cx| tasks.reload(cx));
            if let Err(error) = refreshed {
                tracing::debug!(%error, "the tasks closed before they were refreshed");
            }
        }));
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let (view, today) = (self.view, self.today);
        let filters = match view {
            TaskView::All => self.view_state.filters.clone(),
            TaskView::Today | TaskView::Upcoming | TaskView::Done => TaskFilters::default(),
        };
        let includes_done = self.includes_done();
        let loaded = self.context.run(cx, move |core, window| {
            tasks_for_view(core, window, view, &filters, includes_done, today)
        });
        self.load = Some(cx.spawn(async move |tasks, cx| {
            let loaded = loaded.await;
            let shown = tasks.update(cx, |tasks, cx| tasks.show(view, loaded, cx));
            if let Err(error) = shown {
                tracing::debug!(%error, "the tasks closed before they were read");
            }
        }));
        self.load_note_tasks(cx);
        cx.notify();
    }

    fn show(
        &mut self,
        view: TaskView,
        loaded: Result<Vec<Arc<TaskRecord>>, String>,
        cx: &mut Context<Self>,
    ) {
        self.load = None;
        cx.notify();
        match loaded {
            Ok(records) if self.fetched[slot(view)].as_ref() == Some(&records) => {
                self.error = None;
            }
            Ok(records) => {
                self.error = None;
                self.fetched[slot(view)] = Some(records);
                self.rebuild();
            }
            Err(error) => {
                tracing::error!(%error, "the tasks could not be read");
                self.fetched[slot(view)] = None;
                self.error = Some(error.into());
                self.rebuild();
            }
        }
    }

    pub fn expanded_note_tasks(&self) -> Option<&Result<Records, SharedString>> {
        let (path, tasks) = self.note_tasks.as_ref()?;
        let record = self.expanded_record()?;
        (**path == *record.note_path).then_some(tasks)
    }

    pub(super) fn load_note_tasks(&mut self, cx: &mut Context<Self>) {
        let record = self.expanded_record();
        let Some(record) = record.filter(|record| record.subtask_total > 0) else {
            self.note_tasks = None;
            self.note_load = None;
            return;
        };
        let (path, today) = (record.note_path.clone(), self.today);
        let shown_path = SharedString::from(path.clone());
        let loaded = self.context.run(cx, move |core, window| {
            tasks_in_notes(core, window, vec![path], today)
        });
        self.note_load = Some(cx.spawn(async move |tasks, cx| {
            let loaded = loaded.await.map(Records::new).map_err(SharedString::from);
            let shown = tasks.update(cx, |tasks, cx| {
                tasks.note_load = None;
                tasks.note_tasks = Some((shown_path, loaded));
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the tasks closed before the subtasks were read");
            }
        }));
    }
}

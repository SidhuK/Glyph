mod completion;
mod editing;
mod loading;
mod rows;
mod undo;
mod writing;

use std::{collections::HashMap, rc::Rc, sync::Arc};

use chrono::NaiveDate;
use glyph_core::{
    api::{TaskRecord, TaskView},
    tasks::{
        create::TaskTarget,
        held::HeldTasks,
        identity::TaskKey,
        view_state::{TaskViewState, task_view_state},
        views::TaskRow,
    },
};
use gpui::{Context, SharedString, Subscription, Task};

pub use self::{
    editing::{QuickAddPlace, card_id},
    rows::WEEK_DAYS,
    undo::{UNDO_EXIT, UndoKind, UndoNotice, UndoNotices},
};
use crate::{
    app::{SaveRegistration, day},
    shell::{ShellContext, SpaceEvent, Writer},
};

pub type Records = Rc<Vec<Arc<TaskRecord>>>;

pub const NEW_TASK: &str = "new-task";
const VIEWS: usize = 4;

pub const fn slot(view: TaskView) -> usize {
    match view {
        TaskView::Today => 0,
        TaskView::Upcoming => 1,
        TaskView::All => 2,
        TaskView::Done => 3,
    }
}

pub struct Tasks {
    context: ShellContext,
    today: NaiveDate,
    view: TaskView,
    view_state: TaskViewState,
    fetched: [Option<Vec<Arc<TaskRecord>>>; VIEWS],
    records: Records,
    rows: Rc<Vec<TaskRow>>,
    day_rows: Rc<HashMap<NaiveDate, usize>>,
    error: Option<SharedString>,
    held: HeldTasks,
    holds: HashMap<TaskKey, Task<()>>,
    undo: UndoNotices,
    expanded: Option<SharedString>,
    note_tasks: Option<(SharedString, Result<Records, SharedString>)>,
    note_load: Option<Task<()>>,
    quick_add: Option<QuickAddPlace>,
    target: Option<TaskTarget>,
    shows_completed: bool,
    week_start: NaiveDate,
    writer: Writer,
    load: Option<Task<()>>,
    refresh: Option<Task<()>>,
    _saves: SaveRegistration,
    _changes: [Subscription; 2],
}

impl Tasks {
    pub fn new(context: &ShellContext, cx: &mut Context<Self>) -> Self {
        let day = day(cx).clone();
        let today = day.read(cx).today();
        let writer = Writer::start(context.access(), cx);
        let changes = [
            cx.subscribe(&context.changes, |tasks, _, event, cx| match event {
                SpaceEvent::Changed(_) | SpaceEvent::Indexed => tasks.refresh_soon(cx),
            }),
            cx.observe(&day, |tasks, day, cx| {
                let today = day.read(cx).today();
                if tasks.today != today {
                    tasks.today = today;
                    tasks.week_start = today;
                    tasks.fetched = Default::default();
                    tasks.reload(cx);
                }
            }),
        ];
        let pending = writer.clone();
        let saves = context.saves.register(move |cx| {
            let written = pending.run(|_, _| ());
            cx.background_executor()
                .spawn(async move { written.await.map_err(|error| error.to_string()) })
        });
        let mut tasks = Self {
            view_state: task_view_state(&context.core, &context.space),
            context: context.clone(),
            today,
            view: TaskView::Today,
            fetched: Default::default(),
            records: Records::default(),
            rows: Rc::default(),
            day_rows: Rc::default(),
            error: None,
            held: HeldTasks::default(),
            holds: HashMap::new(),
            undo: UndoNotices::default(),
            expanded: None,
            note_tasks: None,
            note_load: None,
            quick_add: None,
            target: None,
            shows_completed: false,
            week_start: today,
            writer,
            load: None,
            refresh: None,
            _saves: saves,
            _changes: changes,
        };
        tasks.reload(cx);
        tasks
    }

    pub fn context(&self) -> &ShellContext {
        &self.context
    }

    pub fn today(&self) -> NaiveDate {
        self.today
    }

    pub fn view(&self) -> TaskView {
        self.view
    }

    pub fn view_state(&self) -> &TaskViewState {
        &self.view_state
    }

    pub fn is_ready(&self) -> bool {
        self.fetched[slot(self.view)].is_some()
    }

    pub fn is_loading(&self) -> bool {
        self.load.is_some()
    }

    pub fn error(&self) -> Option<&SharedString> {
        self.error.as_ref()
    }

    pub fn records(&self) -> &Records {
        &self.records
    }

    pub fn rows(&self) -> &Rc<Vec<TaskRow>> {
        &self.rows
    }

    pub fn row_of_day(&self, day: NaiveDate) -> Option<usize> {
        self.day_rows.get(&day).copied()
    }

    pub fn held(&self) -> &HeldTasks {
        &self.held
    }

    pub fn undo(&self) -> &UndoNotices {
        &self.undo
    }

    pub fn is_expanded(&self, id: &str) -> bool {
        self.expanded.as_deref() == Some(id)
    }

    pub fn has_expanded(&self) -> bool {
        self.expanded.is_some()
    }

    pub fn quick_add(&self) -> Option<&QuickAddPlace> {
        self.quick_add.as_ref()
    }

    pub fn week_start(&self) -> NaiveDate {
        self.week_start
    }
}

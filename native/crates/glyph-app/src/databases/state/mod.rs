mod active;
mod changing;
mod columns;
mod lane_rename;
mod loading;
mod moving;
mod reading;
mod refreshing;
mod row_actions;
mod rows;
mod signal;

use std::{
    collections::{BTreeMap, VecDeque},
    rc::Rc,
};

use glyph_core::{
    CoreEvent,
    api::{DatabaseDocument, DatabaseSummary},
};
use gpui::{AppContext as _, Context, SharedString, Subscription, Task};

pub use self::{active::ActiveView, moving::RowMove, rows::Rows, signal::init};
use self::{changing::Change, signal::CollectionSignal};
use crate::{
    app::{SaveRegistration, core_events},
    shell::{DatabaseRequest, NavigationEvent, ShellContext, SpaceEvent, Writer},
};

pub struct Collections {
    context: ShellContext,
    summaries: Option<Rc<Vec<DatabaseSummary>>>,
    database: Option<String>,
    view: Option<String>,
    document: Option<DatabaseDocument>,
    epoch: usize,
    pending: VecDeque<Change>,
    active: Option<Rc<ActiveView>>,
    rows: Rows,
    selected_row: Option<SharedString>,
    status_colors: Rc<BTreeMap<String, String>>,
    is_creating: bool,
    is_stale: bool,
    error: Option<SharedString>,
    lane_error: Option<SharedString>,
    writer: Writer,
    load: Option<Task<()>>,
    more: Option<Task<()>>,
    refresh: Option<Task<()>>,
    _saves: SaveRegistration,
    _changes: [Subscription; 4],
}

impl Collections {
    pub fn new(context: &ShellContext, cx: &mut Context<Self>) -> Self {
        let writer = Writer::start(context.access(), cx);
        let changes = [
            cx.subscribe(&context.changes, |collections, _, event, cx| match event {
                SpaceEvent::Changed(refresh) => {
                    if collections.is_changed_by(refresh) {
                        collections.refresh_soon(cx);
                    }
                }
                SpaceEvent::Indexed => collections.refresh_soon(cx),
            }),
            cx.subscribe(&context.navigation, |collections, _, event, cx| {
                if *event == NavigationEvent::DatabaseRequested {
                    collections.follow_request(cx);
                }
            }),
            cx.subscribe(
                &CollectionSignal::global(cx),
                |collections, _, change, cx| collections.follow_other(change, cx),
            ),
            cx.subscribe(&core_events(cx), |collections, _, envelope, cx| {
                if let CoreEvent::StatusColorsChanged { space, colors } = &envelope.event
                    && *space == *collections.context.space
                {
                    collections.status_colors = Rc::new(colors.clone());
                    cx.notify();
                }
            }),
        ];
        let queue = writer.clone();
        let saves = context.saves.register(move |cx| {
            let written = queue.run(|_, _| ());
            cx.background_spawn(async move { written.await.map_err(|error| error.to_string()) })
        });
        let mut collections = Self {
            context: context.clone(),
            summaries: None,
            database: None,
            view: None,
            document: None,
            epoch: 0,
            pending: VecDeque::new(),
            active: None,
            rows: Rows::default(),
            selected_row: None,
            status_colors: Rc::default(),
            is_creating: false,
            is_stale: false,
            error: None,
            lane_error: None,
            writer,
            load: None,
            more: None,
            refresh: None,
            _saves: saves,
            _changes: changes,
        };
        if !collections.follow_request(cx) {
            collections.reload(cx);
        }
        collections
    }

    fn follow_request(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(pane) = self.context.pane.clone() else {
            return false;
        };
        let request = self
            .context
            .navigation
            .update(cx, |navigation, _| navigation.take_database_request(&pane));
        match request {
            Some(DatabaseRequest::Open(id)) => self.open_database(&id, cx),
            Some(DatabaseRequest::Create) => {
                self.set_creating(true, cx);
                self.reload(cx);
            }
            None => return false,
        }
        true
    }

    pub fn context(&self) -> &ShellContext {
        &self.context
    }

    pub fn summaries(&self) -> Option<&Rc<Vec<DatabaseSummary>>> {
        self.summaries.as_ref()
    }

    pub fn active(&self) -> Option<&Rc<ActiveView>> {
        self.active.as_ref()
    }

    pub fn rows(&self) -> &Rows {
        &self.rows
    }

    pub fn selected_view(&self) -> Option<&str> {
        self.view.as_deref()
    }

    pub fn status_colors(&self) -> &Rc<BTreeMap<String, String>> {
        &self.status_colors
    }

    pub fn error(&self) -> Option<&SharedString> {
        self.error.as_ref()
    }

    pub fn lane_error(&self) -> Option<&SharedString> {
        self.lane_error.as_ref()
    }

    pub fn is_creating(&self) -> bool {
        self.is_creating
    }

    pub fn is_ready(&self) -> bool {
        self.summaries.is_some()
    }

    pub fn is_loading(&self) -> bool {
        self.load.is_some() || !self.pending.is_empty()
    }

    pub fn selected_row(&self) -> Option<&SharedString> {
        self.selected_row.as_ref()
    }

    pub fn select_row(&mut self, path: Option<SharedString>, cx: &mut Context<Self>) {
        if self.selected_row != path {
            self.selected_row = path;
            cx.notify();
        }
    }

    pub fn set_creating(&mut self, creating: bool, cx: &mut Context<Self>) {
        self.is_creating = creating;
        cx.notify();
    }

    pub fn set_error(&mut self, error: Option<SharedString>, cx: &mut Context<Self>) {
        self.error = error;
        cx.notify();
    }

    pub fn set_lane_error(&mut self, error: Option<SharedString>, cx: &mut Context<Self>) {
        self.lane_error = error;
        cx.notify();
    }
}

mod editing;
mod header;
mod items;
mod render;
mod undo_bar;

use std::{cell::Cell, rc::Rc};

use glyph_core::tasks::filters::TaskFilterKind;
use gpui::{
    AppContext as _, Bounds, Context, Entity, FocusHandle, ListAlignment, ListOffset, ListState,
    Pixels, SharedString, Size, Subscription, Window, px,
};

pub use self::items::PaneItem;
use super::{
    board::BoardState, drag::DragState, quick_add::QuickAdd, row::TitleEditor, state::Tasks,
    widgets::SpacePaths,
};
use crate::shell::ShellContext;

const OVERDRAW: f32 = 300.;
const VIEWS: usize = 4;

struct OpenEditor {
    editor: Entity<TitleEditor>,
    _cancel: Subscription,
}

pub struct TasksPane {
    tasks: Entity<Tasks>,
    paths: Entity<SpacePaths>,
    list: ListState,
    scrolled: ListOffset,
    items: Vec<PaneItem>,
    keys: Vec<SharedString>,
    viewport: Size<Pixels>,
    editor: Option<OpenEditor>,
    expanded_at: Rc<Cell<Bounds<Pixels>>>,
    is_pressed_outside: bool,
    row_focus: FocusHandle,
    returns_to: Option<SharedString>,
    tab_focus: [FocusHandle; VIEWS],
    quick_add: Option<(SharedString, Entity<QuickAdd>)>,
    pending_filter: Option<TaskFilterKind>,
    board: BoardState,
    drag: DragState,
    _changes: Subscription,
}

impl TasksPane {
    pub fn new(context: &ShellContext, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let tasks = cx.new(|cx| Tasks::new(context, cx));
        Self {
            paths: cx.new(|_| SpacePaths::new(context)),
            list: ListState::new(0, ListAlignment::Top, px(OVERDRAW)),
            scrolled: ListOffset::default(),
            items: Vec::new(),
            keys: Vec::new(),
            viewport: Size::default(),
            editor: None,
            expanded_at: Rc::default(),
            is_pressed_outside: false,
            row_focus: cx.focus_handle(),
            returns_to: None,
            tab_focus: std::array::from_fn(|_| cx.focus_handle()),
            quick_add: None,
            pending_filter: None,
            board: BoardState::default(),
            drag: DragState::default(),
            _changes: cx.observe(&tasks, |_, _, cx| cx.notify()),
            tasks,
        }
    }

    pub fn tasks(&self) -> &Entity<Tasks> {
        &self.tasks
    }

    pub fn paths(&self) -> &Entity<SpacePaths> {
        &self.paths
    }

    pub fn list(&self) -> &ListState {
        &self.list
    }

    pub fn viewport(&self) -> Size<Pixels> {
        self.viewport
    }

    pub fn board(&self) -> &BoardState {
        &self.board
    }

    pub fn board_mut(&mut self) -> &mut BoardState {
        &mut self.board
    }

    pub fn drag(&self) -> &DragState {
        &self.drag
    }

    pub fn drag_mut(&mut self) -> &mut DragState {
        &mut self.drag
    }

    pub fn pending_filter(&self) -> Option<TaskFilterKind> {
        self.pending_filter
    }

    pub fn set_pending_filter(&mut self, kind: Option<TaskFilterKind>, cx: &mut Context<Self>) {
        self.pending_filter = kind;
        cx.notify();
    }
}

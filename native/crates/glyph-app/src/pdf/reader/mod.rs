mod bars;
mod comment;
mod editing;
mod keys;
mod marks;
mod pages;
mod pointer;
mod popup;
mod rescue;
mod saving;
mod select;
#[cfg(test)]
pub mod testing;
mod text_note;
mod toolbar;
mod view;

use std::{collections::HashMap, rc::Rc, sync::Arc};

use glyph_core::api::{PdfLink, PdfLock};
use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, Pixels, ScrollHandle, SharedString, Size,
    Task,
};

use self::{
    comment::CommentBar, pages::Picture, pointer::Press, saving::Saving, text_note::TextDraft,
};
use super::{
    engine::{Engine, Opened, PageShape, PageText},
    layout::Layout,
    notes::{NoteId, Notes},
    selection::Selection,
};
use crate::shell::ShellContext;

pub use keys::init;
pub use rescue::rescue;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Highlight,
    Text,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub page: usize,
    pub below: f32,
    pub scale: Option<f32>,
}

pub enum ReaderEvent {
    Settled,
}

pub struct Reader {
    context: ShellContext,
    path: SharedString,
    engine: Engine,
    shapes: Rc<[PageShape]>,
    links: Vec<PdfLink>,
    lock: Option<PdfLock>,
    layout: Option<Layout>,
    wanted: Option<Place>,
    viewport: Size<Pixels>,
    scroll: ScrollHandle,
    pictures: HashMap<usize, Picture>,
    drawing: HashMap<usize, (f32, u64, Task<()>)>,
    texts: HashMap<usize, Option<Arc<PageText>>>,
    reading: HashMap<usize, Task<()>>,
    stale: HashMap<usize, u64>,
    edition: u64,
    notes: Notes,
    tool: Tool,
    selected: Option<NoteId>,
    picking_color: bool,
    comment: Option<CommentBar>,
    draft: Option<TextDraft>,
    selection: Option<Selection>,
    press: Option<Press>,
    hovered: Option<NoteId>,
    pinned: Option<NoteId>,
    over_link: bool,
    copying: Option<Task<()>>,
    saving: Saving,
    focus: FocusHandle,
}

impl EventEmitter<ReaderEvent> for Reader {}

impl Reader {
    pub fn new(
        context: ShellContext,
        path: SharedString,
        opened: Opened,
        etag: String,
        place: Option<Place>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.on_release(Self::released).detach();
        Self {
            context,
            path,
            engine: opened.engine,
            shapes: opened.pages.into(),
            links: opened.links,
            lock: opened.lock,
            layout: None,
            wanted: place,
            viewport: Size::default(),
            scroll: ScrollHandle::new(),
            pictures: HashMap::new(),
            drawing: HashMap::new(),
            texts: HashMap::new(),
            reading: HashMap::new(),
            stale: HashMap::new(),
            edition: 0,
            notes: Notes::new(opened.notes),
            tool: Tool::Select,
            selected: None,
            picking_color: false,
            comment: None,
            draft: None,
            selection: None,
            press: None,
            hovered: None,
            pinned: None,
            over_link: false,
            copying: None,
            saving: Saving::new(etag),
            focus: cx.focus_handle(),
        }
    }

    pub fn moved(&mut self, path: SharedString, cx: &mut Context<Self>) {
        self.path = path;
        cx.notify();
    }

    fn released(&mut self, cx: &mut App) {
        for (_, picture) in self.pictures.drain() {
            picture.discard(cx);
        }
        self.write_last_edits(cx);
    }

    fn has_typing(&self, cx: &App) -> bool {
        let writes = self.draft.as_ref().is_some_and(|draft| draft.has_text(cx));
        writes || self.typed_comment(cx).is_some()
    }

    fn can_edit(&self) -> bool {
        self.lock.is_none()
    }
}

impl Focusable for Reader {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

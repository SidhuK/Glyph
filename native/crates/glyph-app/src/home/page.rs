use std::{collections::HashMap, rc::Rc, sync::Arc};

use glyph_core::{
    activity::DaySpan,
    folio::{FolioQuery, FolioScope},
    home::{HomeActivity, HomeView},
    rel_path::parent_dir,
    settings::{FileTreeSortMode, FolioArea, FolioDetail},
};
use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, Pixels, ScrollHandle, SharedString, Size,
    Subscription, Task, Window,
};

use super::{
    flight::{Doors, FrameClock, Moves, Pose},
    folder_art::FolderArt,
    ghosts::Ghost,
    layout::{Layout, column_width},
    look::CardLook,
    memory::{keep_art, take_art},
    scene::{Dated, NewestNotes, Request, Scene, Setup},
    year::{YearEvent, YearTray},
};
use crate::{
    app::{day, minute},
    notes::{Extras, ListedFiles, NoteItems, NoteList, NoteQuery},
    shell::ShellContext,
    theme::TextColor,
};

#[derive(Clone, PartialEq)]
pub(super) struct Wanted {
    pub request: Request,
    pub glance: Option<String>,
    pub setup: Setup,
}

pub struct HomePage {
    pub(super) context: ShellContext,
    pub(super) extras: Entity<Extras>,
    pub(super) tray: Entity<YearTray>,
    pub(super) focus: FocusHandle,
    pub(super) scroll: ScrollHandle,
    pub(super) size: Size<Pixels>,
    pub(super) span: Option<DaySpan>,
    pub(super) glance: Option<String>,
    pub(super) hovered: Option<String>,
    pub(super) folder_focus: HashMap<String, FocusHandle>,
    pub(super) scene: Option<Rc<Scene>>,
    pub(super) layout: Rc<Layout>,
    pub(super) folder_moves: Moves,
    pub(super) card_moves: Moves,
    pub(super) lifts: Moves,
    pub(super) ghosts: Vec<Ghost>,
    pub(super) doors: Doors,
    pub(super) is_flying: bool,
    pub(super) clock: FrameClock,
    pub(super) art: FolderArt,
    pub(super) newest: Entity<NoteList>,
    pub(super) listed: Entity<NoteList>,
    pub(super) newest_items: Option<Rc<NoteItems>>,
    pub(super) newest_notes: NewestNotes,
    pub(super) dated: Dated,
    pub(super) setup: Setup,
    pub(super) wanted: Option<Wanted>,
    pub(super) activity: Option<(Request, Arc<HomeActivity>)>,
    pub(super) arranged: Option<(Request, Rc<NoteItems>)>,
    pub(super) revision: usize,
    pub(super) reading: Option<Task<()>>,
    pub(super) arranging: Option<Task<()>>,
    pub(super) is_stale: bool,
    pub(super) error: Option<SharedString>,
    _changes: Vec<Subscription>,
}

impl HomePage {
    pub fn new(context: ShellContext, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let list = |cx: &mut Context<Self>| {
            cx.new(|cx| NoteList::new(context.access(), &context.changes, cx))
        };
        let (newest, listed) = (list(cx), list(cx));
        let extras = cx.new(|cx| Extras::new(context.access(), &context.changes, cx));
        let tray = cx.new(YearTray::new);
        let (day, minute) = (day(cx).clone(), minute(cx).clone());
        let changes = vec![
            keep_art(cx),
            cx.observe(&context.files, |page, _, cx| page.follow_files(cx)),
            cx.observe(&context.sidebar, |_, _, cx| cx.notify()),
            cx.observe(&day, |_, _, cx| cx.notify()),
            cx.observe(&minute, |_, _, cx| cx.notify()),
            cx.observe(&extras, |_, _, cx| cx.notify()),
            cx.observe(&tray, |_, _, cx| cx.notify()),
            cx.observe(&newest, |page, _, cx| page.follow_newest(cx)),
            cx.observe(&listed, |page, _, cx| page.arrange(cx)),
            cx.subscribe(&tray, |page, _, event, cx| match event {
                YearEvent::Picked(span) => page.show_span(*span, cx),
            }),
        ];
        let mut page = Self {
            extras,
            tray,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            size: Size::default(),
            span: None,
            glance: None,
            hovered: None,
            folder_focus: HashMap::new(),
            scene: None,
            layout: Rc::default(),
            folder_moves: Moves::default(),
            card_moves: Moves::default(),
            lifts: Moves::default(),
            ghosts: Vec::new(),
            doors: Doors::default(),
            is_flying: false,
            clock: FrameClock::default(),
            art: take_art(cx),
            newest,
            listed,
            newest_items: None,
            newest_notes: NewestNotes::default(),
            dated: Dated::default(),
            setup: Setup::default(),
            wanted: None,
            activity: None,
            arranged: None,
            revision: 0,
            reading: None,
            arranging: None,
            is_stale: false,
            error: None,
            _changes: changes,
            context,
        };
        page.follow_files(cx);
        page
    }

    fn follow_files(&mut self, cx: &mut Context<Self>) {
        let known = self.context.files.read(cx).appearances();
        if *known != *self.setup.appearance {
            self.setup.appearance = Arc::new(known.clone());
            cx.notify();
        }
    }

    pub(super) fn note_query(&self, scope: FolioScope, files: ListedFiles) -> NoteQuery {
        NoteQuery {
            notes: FolioQuery {
                scope,
                sort: FileTreeSortMode::ModifiedDesc,
                ..FolioQuery::default()
            },
            files,
            templates_folder: self.setup.templates_folder.clone(),
        }
    }

    pub(super) fn sync(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.glance = self.hovered.clone().or_else(|| self.focused_folder(window));
        let settings = self.context.settings(cx);
        let files = match settings.ui.show_non_markdown_files {
            true => ListedFiles::All,
            false => ListedFiles::Canvases,
        };
        self.setup.templates_folder = settings.templates.folder.clone();
        self.setup.daily_notes_folder = settings.daily_notes.folder.clone();
        self.setup.shows_folders = settings
            .ui
            .folio_visibility
            .shows(FolioArea::Page, FolioDetail::Folders);
        let query = self.note_query(FolioScope::All, files);
        self.newest.update(cx, |newest, cx| newest.show(query, cx));
        let wanted = Wanted {
            request: Request {
                scope: self.context.sidebar.read(cx).scope().clone(),
                span: self.shown_span(cx),
            },
            glance: self.glance.clone(),
            setup: self.setup.clone(),
        };
        if self.wanted.as_ref() != Some(&wanted) {
            self.wanted = Some(wanted);
            self.recall_scene(cx);
            self.refresh(cx);
        }
        self.fit(cx);
    }

    pub(super) fn card_look(&self, cx: &App) -> CardLook {
        CardLook::of(self.context.settings(cx))
    }

    pub(super) fn shows_year(&self, cx: &App) -> bool {
        let visibility = &self.context.settings(cx).ui.folio_visibility;
        visibility.shows(FolioArea::Page, FolioDetail::Year)
    }

    fn shown_span(&self, cx: &App) -> Option<DaySpan> {
        self.span.filter(|_| self.shows_year(cx))
    }

    fn fit(&mut self, cx: &mut Context<Self>) {
        let width = column_width(self.size.width.into());
        self.tray.update(cx, |tray, _| tray.fit(width));
        let look = self.card_look(cx);
        if (width != self.layout.width || look != self.layout.look)
            && let Some(scene) = &self.scene
        {
            let layout = Layout::of(scene, look, width);
            if layout.is_stretched_from(&self.layout) {
                let folders = scene.activity.folders.iter().zip(&layout.shelf.spots);
                for (folder, spot) in folders {
                    let place = Pose::at(spot.x, layout.shelf_top + spot.y);
                    self.folder_moves.stretch(&folder.path, place);
                }
                for (note, spot) in scene.cards.notes.iter().zip(&layout.cards.spots) {
                    let place = Pose::at(spot.x, spot.y);
                    self.card_moves.stretch(&note.note_path, place);
                }
            }
            self.layout = Rc::new(layout);
            self.ghosts.clear();
            cx.notify();
        }
    }

    pub(super) fn settle_down(&mut self) {
        self.folder_moves.clear();
        self.card_moves.clear();
        self.ghosts.clear();
    }

    pub(super) fn folder_color(&self, folder: &str) -> Option<TextColor> {
        let color = glyph_core::home::folder_color(folder, &self.setup.appearance)?;
        TextColor::from_id(color.as_str())
    }

    pub(super) fn error(&self, cx: &Context<Self>) -> Option<SharedString> {
        let newest = self.newest.read(cx).error();
        let failed = self.error.as_ref().or(newest);
        failed.or(self.listed.read(cx).error()).cloned()
    }

    pub(super) fn retry(&mut self, cx: &mut Context<Self>) {
        for list in [&self.newest, &self.listed] {
            list.update(cx, NoteList::reload);
        }
        self.dated = Dated::default();
        self.revision += 1;
        self.refresh(cx);
    }

    pub(super) fn listed_items(&self) -> Option<&Rc<NoteItems>> {
        self.arranged.as_ref().map(|(_, items)| items)
    }

    pub(super) fn read_more(&self, cx: &mut Context<Self>) {
        self.listed.update(cx, NoteList::read_more);
    }

    pub(super) fn show_span(&mut self, span: Option<DaySpan>, cx: &mut Context<Self>) {
        self.span = span;
        cx.notify();
    }

    pub(super) fn show_place(
        &mut self,
        place: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        self.hovered = None;
        self.context.browse_folder(place.unwrap_or_default(), cx);
        cx.notify();
    }

    pub(super) fn hover_folder(&mut self, folder: &str, is_over: bool, cx: &mut Context<Self>) {
        if is_over {
            self.hovered = Some(folder.to_owned());
        } else if self.hovered.as_deref() == Some(folder) {
            self.hovered = None;
        }
        cx.notify();
    }

    fn focused_folder(&self, window: &Window) -> Option<String> {
        if !window.last_input_was_keyboard() {
            return None;
        }
        let mut handles = self.folder_focus.iter();
        let focused = handles.find(|(_, handle)| handle.is_focused(window))?;
        Some(focused.0.clone())
    }

    pub(super) fn step_back(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.shown_span(cx).is_some() {
            self.show_span(None, cx);
            return true;
        }
        let scope = self.context.sidebar.read(cx).scope().clone();
        if scope.name().is_none() {
            return false;
        }
        let place = HomeView::of(&scope).place;
        let above = place.as_deref().map(parent_dir);
        self.show_place(above.filter(|above| !above.is_empty()), window, cx);
        true
    }
}

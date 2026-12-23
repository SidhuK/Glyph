mod actions;
mod contents;
mod dragging;
mod events;
mod extract;
mod files;
mod folds;
mod format;
mod fresh;
mod front;
mod ink;
mod keys;
mod link_hover;
mod links;
mod menu;
mod opening;
mod passage;
mod places;
mod pointer;
mod previews;
mod raw;
mod render;
mod spelling;
mod states;
mod surface;
mod target;
mod templates;
mod upkeep;
mod vim;

use std::rc::Rc;

use glyph_core::workspace::links::LinkedFile;
use gpui::{
    AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, SharedString,
    Subscription, Task, Window,
};
use markraft_core::Node;
use markraft_gpui::EditorView;

use super::{
    EditorMode, EditorSettings, SharedHost,
    commands::note_focused,
    find::FindBar,
    popups::Popup,
    present::GlyphPresenter,
    rollover::Rollover,
    session::{NoteSession, OpenAs},
    settings::ActiveSettings,
    suggest::SuggestMenu,
};
use crate::i18n::Language;

pub use actions::Paint;
use contents::Contents;
use dragging::TextDrag;
pub use format::Format;
pub use fresh::{Arrival, FreshBlock};
use front::FrontPanel;
pub use link_hover::HoveredLink;
pub use links::EXAMPLE_ADDRESS;
pub use passage::{Passage, PassageEdit, PassageRefusal};
use pointer::Press;
use raw::RawView;
use render::LookKey;
use spelling::Spelling;
pub use surface::Surface;
use upkeep::Mentions;
use vim::VimBar;

#[derive(Clone, Debug)]
pub struct EditorOptions {
    pub surface: Surface,
    pub mode: EditorMode,
    pub raw_when_large: bool,
    pub placeholder: Option<SharedString>,
    pub read_only: bool,
    pub highlight: SharedString,
}

impl Default for EditorOptions {
    fn default() -> Self {
        Self {
            surface: Surface::Pane,
            mode: EditorMode::Edit,
            raw_when_large: false,
            placeholder: None,
            read_only: false,
            highlight: SharedString::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum NoteEvent {
    ModeChanged(EditorMode),
    Saved,
    Conflict,
    OpenNote(LinkedFile),
    Search(SharedString),
    LinkHovered(Option<HoveredLink>),
    Scrolled,
}

pub struct NoteEditor {
    pub(super) session: Entity<NoteSession>,
    pub(super) options: EditorOptions,
    pub(super) settings: EditorSettings,
    pub(super) view: Option<Entity<EditorView>>,
    pub(super) presenter: Option<Rc<GlyphPresenter>>,
    raw: Option<RawView>,
    pub(super) mode: EditorMode,
    focus: FocusHandle,
    focus_on_open: bool,
    entered: bool,
    look: Option<LookKey>,
    scrolling: Option<Task<()>>,
    press: Option<Press>,
    drag: Option<TextDrag>,
    hovered_link: Option<HoveredLink>,
    link_check: Option<Task<()>>,
    mentioned: Option<Mentions>,
    kept_branches: Vec<String>,
    pub(super) menu: Option<SuggestMenu>,
    pub(super) dismissed: Option<usize>,
    pub(super) popup: Option<Popup>,
    pub(super) find: Option<FindBar>,
    front: Option<FrontPanel>,
    contents: Contents,
    vim: VimBar,
    spelling: Spelling,
    pub(super) rollover: Rollover,
    pub(super) fresh: Option<FreshBlock>,
    seen: Option<Node>,
    view_events: Vec<Subscription>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<NoteEvent> for NoteEditor {}

impl Focusable for NoteEditor {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        match &self.view {
            Some(view) => view.read(cx).focus_handle(cx),
            None => self.focus.clone(),
        }
    }
}

impl NoteEditor {
    pub fn new(
        host: SharedHost,
        options: EditorOptions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mode = options.mode;
        let open_as = OpenAs {
            mode,
            raw_when_large: options.raw_when_large,
        };
        let session = cx.new(|cx| NoteSession::new(host, open_as, cx));
        let mut subscriptions = vec![
            cx.subscribe_in(&session, window, Self::session_event),
            cx.observe(&session, |_, _, cx| cx.notify()),
            cx.observe_global_in::<ActiveSettings>(window, |editor, window, cx| {
                editor.settings_changed(window, cx);
            }),
            cx.observe_global::<Language>(Self::language_changed),
        ];
        let focus = cx.focus_handle();
        let focused = cx.on_focus_in(&focus, window, |note, window, cx| {
            note.enter(cx);
            if !note.options.surface.fits_content() {
                note_focused(cx.weak_entity(), window, cx);
            }
        });
        subscriptions.push(focused);
        let mut note = Self {
            session,
            options,
            settings: ActiveSettings::get(cx),
            view: None,
            presenter: None,
            raw: None,
            mode,
            focus,
            focus_on_open: false,
            entered: false,
            look: None,
            scrolling: None,
            press: None,
            drag: None,
            hovered_link: None,
            link_check: None,
            mentioned: None,
            kept_branches: Vec::new(),
            menu: None,
            dismissed: None,
            popup: None,
            find: None,
            front: None,
            contents: Contents::new(cx),
            vim: VimBar::default(),
            spelling: Spelling::new(),
            rollover: Rollover::default(),
            fresh: None,
            seen: None,
            view_events: Vec::new(),
            _subscriptions: subscriptions,
        };
        let contents = note.follow_contents_focus(window, cx);
        note._subscriptions.extend(contents);
        note
    }

    pub fn session(&self) -> &Entity<NoteSession> {
        &self.session
    }

    pub fn mode(&self) -> EditorMode {
        self.mode
    }

    pub fn view(&self) -> Option<&Entity<EditorView>> {
        self.view.as_ref()
    }

    pub fn refresh_presentation(&mut self, cx: &mut Context<Self>) {
        if let (Some(presenter), Some(view)) = (&self.presenter, &self.view) {
            presenter.touch();
            view.update(cx, |view, cx| view.refresh_presentation(cx));
        }
    }

    pub fn focus_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match &self.view {
            Some(view) => {
                let focus = view.read(cx).focus_handle(cx);
                window.focus(&focus, cx);
                self.enter(cx);
            }
            None => self.focus_on_open = true,
        }
    }

    fn enter(&mut self, cx: &mut Context<Self>) {
        let presenter = self.presenter.as_ref();
        if presenter.is_some_and(|presenter| presenter.enter()) {
            self.refresh_presentation(cx);
        }
    }
}

#[cfg(test)]
mod tests;

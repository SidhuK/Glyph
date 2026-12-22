mod events;
mod render;
mod surface;

use std::rc::Rc;

use gpui::{
    AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, Global, SharedString,
    Subscription, Window,
};
use markraft_gpui::EditorView;

use super::{
    EditorMode, EditorSettings, SharedHost, present::GlyphPresenter, session::NoteSession,
};

use render::LookKey;
pub use surface::Surface;

#[derive(Clone, Debug)]
pub struct EditorOptions {
    pub surface: Surface,
    pub mode: EditorMode,
    pub placeholder: Option<SharedString>,
    pub read_only: bool,
}

impl Default for EditorOptions {
    fn default() -> Self {
        Self {
            surface: Surface::Pane,
            mode: EditorMode::Edit,
            placeholder: None,
            read_only: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoteEvent {
    ModeChanged(EditorMode),
    Saved,
    OpenNote(SharedString),
}

pub struct NoteEditor {
    pub(super) session: Entity<NoteSession>,
    pub(super) options: EditorOptions,
    pub(super) settings: EditorSettings,
    pub(super) view: Option<Entity<EditorView>>,
    pub(super) presenter: Option<Rc<GlyphPresenter>>,
    pub(super) mode: EditorMode,
    focus: FocusHandle,
    focus_on_open: bool,
    look: Option<LookKey>,
    view_events: Option<Subscription>,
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
        let session = cx.new(|cx| NoteSession::new(host, mode, cx));
        let subscriptions = vec![
            cx.subscribe_in(&session, window, Self::session_event),
            cx.observe(&session, |_, _, cx| cx.notify()),
            cx.observe_global_in::<ActiveSettings>(window, |editor, window, cx| {
                editor.settings_changed(window, cx);
            }),
        ];
        Self {
            session,
            options,
            settings: ActiveSettings::get(cx),
            view: None,
            presenter: None,
            mode,
            focus: cx.focus_handle(),
            focus_on_open: false,
            look: None,
            view_events: None,
            _subscriptions: subscriptions,
        }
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

    pub fn focus_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match &self.view {
            Some(view) => {
                let focus = view.read(cx).focus_handle(cx);
                window.focus(&focus, cx);
            }
            None => self.focus_on_open = true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ActiveSettings(EditorSettings);

impl Global for ActiveSettings {}

impl ActiveSettings {
    pub fn get(cx: &gpui::App) -> EditorSettings {
        cx.try_global::<Self>().copied().unwrap_or_default().0
    }

    pub fn update(cx: &mut gpui::App, change: impl FnOnce(&mut EditorSettings)) {
        let mut settings = Self::get(cx);
        change(&mut settings);
        cx.set_global(Self(settings));
    }
}

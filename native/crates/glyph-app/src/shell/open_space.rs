use glyph_core::{
    api::{OpenedSpace, recent_file_add},
    windows::MAIN_WINDOW_LABEL,
};
use gpui::{AppContext as _, Context, Entity, SharedString, Subscription, Window};

use super::{
    Indexing, Location, Navigation, NavigationEvent, Shell, ShellContext, SpaceChanges,
    session::SessionSaver, slots::ViewKey,
};
use crate::{
    app::{core, saves_in, show_recent_spaces},
    commands::update_menu_state,
    sidebar::{Sidebar, SidebarState},
    ui::report_error,
};

pub(super) struct OpenSpace {
    pub context: ShellContext,
    pub sidebar: Entity<Sidebar>,
    pub indexing: Entity<Indexing>,
    _session: Entity<SessionSaver>,
    _changes: [Subscription; 2],
}

impl Shell {
    pub(super) fn show_space(
        &mut self,
        opened: OpenedSpace,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.reset_views();
        let label = SharedString::from(MAIN_WINDOW_LABEL);
        let space = SharedString::from(opened.info.root.clone());
        let mut tabs = Navigation::default();
        match opened.session {
            Ok(Some(session)) => tabs.restore(&session),
            Ok(None) => {}
            Err(error) => report_error("Could not restore the open tabs", &error, window, cx),
        }
        let navigation = cx.new(|_| tabs);
        let changes =
            cx.new(|cx| SpaceChanges::new(label.clone(), space.clone(), navigation.clone(), cx));
        let saves = saves_in(window, cx);
        let session = cx.new(|cx| SessionSaver::new(navigation.clone(), space.clone(), &saves, cx));
        let context = ShellContext {
            core: core(cx).clone(),
            window: label.clone(),
            space,
            navigation: navigation.clone(),
            layout: self.layout().clone(),
            sidebar: cx.new(|_| SidebarState::default()),
            changes: changes.clone(),
            saves,
        };
        let subscriptions = [
            cx.subscribe(&navigation, Self::on_navigation),
            cx.observe(&navigation, |_, _, cx| cx.notify()),
        ];
        let sidebar = cx.new(|cx| Sidebar::new(context.clone(), cx));
        let indexing = cx.new(|cx| Indexing::start(label, &changes, cx));
        cx.observe(&indexing, |_, _, cx| cx.notify()).detach();
        let welcome_note = opened.info.welcome_note_path;
        self.set_space(
            OpenSpace {
                context: context.clone(),
                sidebar,
                indexing,
                _session: session,
                _changes: subscriptions,
            },
            window,
            cx,
        );
        if let Some(path) = welcome_note {
            context.open(Location::File(path.into()), cx);
        }
        self.follow_note_in_menu(cx);
        cx.defer(show_recent_spaces);
    }

    fn on_navigation(
        &mut self,
        navigation: Entity<Navigation>,
        event: &NavigationEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            NavigationEvent::Moved(_) => self.follow_note_in_menu(cx),
            NavigationEvent::Opened(path) => self.remember_file(path.clone(), cx),
            NavigationEvent::Renamed { from, to } => {
                let old = ViewKey::file(from.clone());
                self.locations.rename(&old, ViewKey::file(to.clone()));
            }
            NavigationEvent::TabsChanged => {
                let open = ViewKey::open_in(navigation.read(cx).tabs());
                self.locations.retain(|key| open.contains(key));
            }
        }
    }

    pub(super) fn follow_note_in_menu(&self, cx: &mut Context<Self>) {
        let context = self.context();
        let has_note = context.is_some_and(|context| {
            let navigation = context.navigation.read(cx);
            navigation.tabs().active_note_path().is_some()
        });
        let is_open = context.is_some();
        update_menu_state(cx, |state| {
            state.space_open = is_open;
            state.markdown_note_open = has_note;
        });
    }

    fn remember_file(&self, path: SharedString, cx: &mut Context<Self>) {
        let Some(context) = self.context() else {
            return;
        };
        let space = context.space.clone();
        context
            .run(cx, move |core, _| {
                if let Err(error) = recent_file_add(core, &path, &space) {
                    tracing::error!(%error, "could not update the recent files");
                }
            })
            .detach();
    }
}

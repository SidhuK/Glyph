use glyph_core::{
    api::{InitialFileTree, OpenedSpace},
    windows::MAIN_WINDOW_LABEL,
};
use gpui::{AppContext as _, Context, Entity, SharedString, Subscription, Window};

use super::{
    AppearanceHost, Indexing, Location, Navigation, NavigationEvent, Shell, ShellContext,
    SpaceAccess, SpaceChanges, panes::PaneArea, session::SessionSaver, spaces::show_space_error,
    steady::Steady,
};
use crate::{
    app::{core, saves_in, show_recent_spaces},
    commands::update_menu_state,
    files::Files,
    git::GitSync,
    sidebar::{Sidebar, SidebarState},
    t,
    tags::Tags,
    ui::report_error,
};

pub(super) struct OpenSpace {
    pub context: ShellContext,
    pub sidebar: Entity<Steady>,
    pub panes: Entity<PaneArea>,
    pub indexing: Entity<Indexing>,
    _session: Entity<SessionSaver>,
    _changes: [Subscription; 4],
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
            Err(error) => report_error(t!("app.restoreTabsFailed"), &error, window, cx),
        }
        let navigation = cx.new(|_| tabs);
        let changes =
            cx.new(|cx| SpaceChanges::new(label.clone(), space.clone(), navigation.clone(), cx));
        let saves = saves_in(window, cx);
        let session = cx.new(|cx| SessionSaver::new(navigation.clone(), space.clone(), &saves, cx));
        let file_tree = opened.file_tree.unwrap_or_else(|error| {
            show_space_error(error, window, cx);
            InitialFileTree::default()
        });
        let access = SpaceAccess {
            core: core(cx).clone(),
            window: label.clone(),
            space: space.clone(),
        };
        let files = cx.new(|cx| Files::new(access.clone(), file_tree, &changes, cx));
        let tags = cx.new(|cx| Tags::new(access.clone(), &changes, cx));
        let git = cx.new(|cx| GitSync::start(access, saves.clone(), window, cx));
        let appearance = cx.new(|_| AppearanceHost::default());
        let context = ShellContext {
            core: core(cx).clone(),
            window: label.clone(),
            space,
            pane: None,
            files: files.clone(),
            tags: tags.clone(),
            appearance: appearance.clone(),
            navigation: navigation.clone(),
            layout: self.layout().clone(),
            sidebar: cx.new(|_| SidebarState::default()),
            changes: changes.clone(),
            saves,
            git,
        };
        let subscriptions = [
            cx.subscribe(&navigation, Self::on_navigation),
            cx.observe(&navigation, |_, _, cx| cx.notify()),
            cx.subscribe_in(&files, window, |_, _, failed, window, cx| {
                show_space_error(failed.0.clone(), window, cx);
            }),
            cx.observe(&appearance, |_, _, cx| cx.notify()),
        ];
        let sidebar = cx.new(|cx| Sidebar::new(context.clone(), cx));
        let sidebar = Steady::new(sidebar, &context, cx);
        let panes = cx.new(|cx| PaneArea::new(context.clone(), cx));
        let indexing = cx.new(|cx| Indexing::start(label, &changes, cx));
        cx.observe(&indexing, |_, _, cx| cx.notify()).detach();
        let welcome_note = opened.info.welcome_note_path;
        self.set_space(
            OpenSpace {
                context: context.clone(),
                sidebar,
                panes,
                indexing,
                _session: session,
                _changes: subscriptions,
            },
            window,
            cx,
        );
        if let Some(restored) = context.open_path(cx) {
            context.remember_recent(&restored, cx);
        }
        if let Some(path) = welcome_note {
            context.open(Location::File(path.into()), cx);
        }
        self.follow_note_in_menu(cx);
        cx.defer(show_recent_spaces);
    }

    fn on_navigation(
        &mut self,
        _: Entity<Navigation>,
        event: &NavigationEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            NavigationEvent::Moved(_) => {
                self.follow_note_in_menu(cx);
                if let Some(context) = self.context().cloned() {
                    context.follow_browsed(cx);
                }
            }
            NavigationEvent::Opened(path) => {
                if let Some(context) = self.context() {
                    context.remember_recent(path, cx);
                }
            }
            NavigationEvent::Renamed { .. }
            | NavigationEvent::TabsChanged
            | NavigationEvent::JumpRequested(_)
            | NavigationEvent::LineRequested(_)
            | NavigationEvent::PageRequested(_)
            | NavigationEvent::DatabaseRequested => {}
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
}

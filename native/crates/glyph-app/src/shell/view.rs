use std::{collections::HashMap, path::Path};

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, Global, IntoElement, Render, Subscription,
    WeakEntity, Window, WindowId, div, prelude::*, px,
};

use super::{
    Location, Navigation, NavigationEvent, PanelId, ShellContext, ShellLayout, ShellSettings,
    layout::SIDEBAR, slots::ViewCache,
};
use crate::{
    commands::SPACE_CONTEXT,
    sidebar::{Sidebar, SidebarState, sidebar_without_space},
    theme::{
        ActiveTheme as _,
        color::fade,
        motion::{Curve, SPRING_SNAPPY},
    },
    ui::{ResizeHandle, ResizesPanes as _, animate, report_error},
};

const SIDEBAR_HANDLE: &str = "sidebar-resize";

#[derive(Default)]
struct OpenShells(HashMap<WindowId, WeakEntity<Shell>>);

impl Global for OpenShells {}

pub(super) fn init(cx: &mut App) {
    cx.set_global(OpenShells::default());
    cx.on_window_closed(|cx, id| {
        cx.global_mut::<OpenShells>().0.remove(&id);
    })
    .detach();
}

pub fn shell_in(window: &Window, cx: &App) -> Option<Entity<Shell>> {
    let shells = cx.global::<OpenShells>();
    shells.0.get(&window.window_handle().window_id())?.upgrade()
}

struct OpenSpace {
    context: ShellContext,
    sidebar: Entity<Sidebar>,
    _navigation: Subscription,
}

pub struct Shell {
    focus: FocusHandle,
    layout: Entity<ShellLayout>,
    space: Option<OpenSpace>,
    opening: bool,
    pub(super) list: ViewCache<()>,
    pub(super) locations: ViewCache<Location>,
    pub(super) panels: ViewCache<PanelId>,
    pub(super) last_panel: Option<PanelId>,
    _changes: [Subscription; 2],
}

impl Focusable for Shell {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Shell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let id = window.window_handle().window_id();
        let shell = cx.weak_entity();
        cx.global_mut::<OpenShells>().0.insert(id, shell);
        let sizes = ShellSettings::get(cx).layout;
        let layout = cx.new(|_| ShellLayout::new(sizes));
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            focus,
            _changes: [
                cx.observe(&layout, |_, _, cx| cx.notify()),
                cx.observe_window_bounds(window, |shell, window, cx| {
                    let layout = shell.layout.clone();
                    layout.update(cx, |layout, cx| layout.follow_window(window, cx));
                }),
            ],
            layout,
            space: None,
            opening: false,
            list: ViewCache::default(),
            locations: ViewCache::default(),
            panels: ViewCache::default(),
            last_panel: None,
        }
    }

    pub fn context(&self) -> Option<&ShellContext> {
        self.space.as_ref().map(|space| &space.context)
    }

    pub fn layout(&self) -> &Entity<ShellLayout> {
        &self.layout
    }

    pub fn set_opening(&mut self, opening: bool, cx: &mut Context<Self>) {
        self.opening = opening;
        cx.notify();
    }

    pub fn open_space(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let path = match path.canonicalize() {
            Ok(path) => path,
            Err(error) => {
                return cx.defer_in(window, move |_, window, cx| {
                    report_error("Could not open the folder", &error, window, cx);
                });
            }
        };
        self.reset_views();
        self.show_sidebar(true, cx);
        let navigation = cx.new(|_| Navigation::default());
        let subscription = cx.subscribe(&navigation, |shell, navigation, event, cx| {
            let NavigationEvent::Moved(location) = event;
            let current = location.clone();
            shell.locations.retain(|location| match location {
                Location::Section(_) => true,
                Location::File(_) => Some(location) == current.as_ref(),
            });
            debug_assert_eq!(navigation.read(cx).current(), current.as_ref());
            cx.notify();
        });
        let context = ShellContext {
            space: path.to_string_lossy().into_owned().into(),
            navigation,
            layout: self.layout.clone(),
            sidebar: cx.new(|_| SidebarState::default()),
        };
        let sidebar = cx.new(|cx| Sidebar::new(context.clone(), cx));
        self.space = Some(OpenSpace {
            context,
            sidebar,
            _navigation: subscription,
        });
        cx.notify();
    }

    pub fn close_space(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.space = None;
        self.reset_views();
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn show_sidebar(&self, shown: bool, cx: &mut Context<Self>) {
        self.layout
            .update(cx, |layout, cx| layout.set_sidebar_collapsed(!shown, cx));
    }

    fn reset_views(&mut self) {
        self.list = ViewCache::default();
        self.locations = ViewCache::default();
        self.panels = ViewCache::default();
        self.last_panel = None;
    }

    pub(super) fn reveal_folder(&mut self, folder: gpui::SharedString, cx: &mut Context<Self>) {
        self.show_sidebar(true, cx);
        if let Some(space) = &self.space {
            let sidebar = space.context.sidebar.clone();
            sidebar.update(cx, |sidebar, cx| sidebar.reveal(folder, cx));
        }
    }

    fn render_sidebar(
        &self,
        collapsed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let sidebar = match &self.space {
            Some(space) => space.sidebar.clone().into_any_element(),
            None => sidebar_without_space(cx).into_any_element(),
        };
        let target = if collapsed { 0. } else { 1. };
        let shown = animate(
            "sidebar",
            target,
            (SPRING_SNAPPY, Curve::SpringSnappy),
            window,
            cx,
        );
        let width = self.layout.read(cx).sizes().sidebar_width;
        let theme = cx.theme();
        let hairline = theme.is_dark() && !theme.is_framed() && !theme.settings.translucent;
        (shown > 0.).then(|| {
            div()
                .relative()
                .flex_none()
                .w(width * shown)
                .h_full()
                .overflow_hidden()
                .opacity(shown.min(1.))
                .bg(theme.sidebar_surface())
                .child(div().w(width.max(width * shown)).h_full().child(sidebar))
                .when(hairline, |sidebar| {
                    sidebar.child(
                        div()
                            .absolute()
                            .top_0()
                            .right_0()
                            .h_full()
                            .w(px(1.))
                            .bg(fade(theme.colors.border_light, 80.)),
                    )
                })
        })
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let collapsed = self.layout.read(cx).sidebar_hidden(window);
        let sidebar = self.render_sidebar(collapsed, window, cx);
        let context = self.context().cloned();
        let main = match &context {
            Some(context) => self
                .render_main_area(context, collapsed, window, cx)
                .into_any_element(),
            None => self.render_welcome(self.opening, cx).into_any_element(),
        };
        let actions = self.render_window_actions(collapsed, cx);
        let theme = cx.theme();
        let (layout, reset) = (self.layout.clone(), self.layout.clone());
        div()
            .id("shell")
            .key_context(if context.is_some() {
                SPACE_CONTEXT
            } else {
                "GlyphWelcome"
            })
            .track_focus(&self.focus)
            .relative()
            .flex()
            .size_full()
            .text_color(theme.colors.text_primary)
            .text_size(theme.scale.text.base)
            .when(theme.is_framed(), |shell| {
                shell.bg(theme.window_frame_surface)
            })
            .on_pane_resize(SIDEBAR_HANDLE, move |position, _, _, cx| {
                layout.update(cx, |layout, cx| layout.resize_sidebar(position.x, cx));
            })
            .children(sidebar)
            .when(!collapsed, |shell| {
                shell.child(
                    ResizeHandle::new(SIDEBAR_HANDLE, gpui::Axis::Horizontal).on_reset(
                        move |_, _, cx| {
                            reset.update(cx, |layout, cx| {
                                layout.resize_sidebar(SIDEBAR.initial, cx)
                            });
                        },
                    ),
                )
            })
            .child(main)
            .child(actions)
    }
}

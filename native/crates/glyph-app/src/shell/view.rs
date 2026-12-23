use futures::channel::oneshot;
use gpui::{
    App, Context, Entity, FocusHandle, Focusable, IntoElement, Render, SharedString, Subscription,
    Window, div, prelude::*, px,
};
use gpui_component::WindowExt as _;

use super::{
    PanelId, ShellContext, ShellLayout, ShellSettings,
    bloom::GlyphBloom,
    columns::Columns,
    indexing_notice::IndexingNotice,
    layout::SIDEBAR,
    layout_store::save_layout,
    open_shells::{remember_shell, remember_space},
    open_space::OpenSpace,
    slots::ViewCache,
    steady::kept,
};
use crate::{
    app::follow_geometry,
    commands::SPACE_CONTEXT,
    community::offer_invite,
    licensing::{License, LockScreen},
    sidebar::sidebar_without_space,
    theme::{
        ActiveTheme as _, SidebarColors as _, SidebarPalette, Theme,
        color::fade,
        motion::{Curve, SPRING_SNAPPY},
    },
    ui::{FollowsDraggedFiles as _, ResizeHandle, ResizesPanes as _, animate},
};

const SIDEBAR_HANDLE: &str = "sidebar-resize";

pub struct Shell {
    focus: FocusHandle,
    layout: Entity<ShellLayout>,
    space: Option<OpenSpace>,
    opening: bool,
    pub(super) bloom: Entity<GlyphBloom>,
    pub(super) list: ViewCache<()>,
    pub(super) panels: ViewCache<PanelId>,
    pub(super) peek: ViewCache<SharedString>,
    pub(super) last_panel: Option<PanelId>,
    lock: Option<Entity<LockScreen>>,
    waiting: Vec<oneshot::Sender<()>>,
    _changes: [Subscription; 7],
}

impl Focusable for Shell {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

fn follow_screen(window: &Window, cx: &mut App) {
    if let Some(screen) = window.display(cx) {
        Theme::set_screen_width(screen.bounds().size.width.into(), cx);
    }
}

impl Shell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        remember_shell(window, cx.weak_entity(), cx);
        let sizes = ShellSettings::get(cx).layout;
        let layout = cx.new(|_| ShellLayout::new(sizes));
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        follow_screen(window, cx);
        Self {
            focus,
            _changes: [
                cx.observe(&layout, |_, _, cx| cx.notify()),
                cx.observe_global_in::<ShellSettings>(window, |shell, window, cx| {
                    if shell.space.is_some() {
                        window.defer(cx, offer_invite);
                    }
                }),
                cx.observe_window_bounds(window, |_, window, cx| {
                    follow_geometry(window, cx);
                    follow_screen(window, cx);
                }),
                cx.subscribe(&layout, |_, layout, _, cx| {
                    save_layout(layout.read(cx).sizes(), cx);
                }),
                cx.observe_global_in::<License>(window, Self::follow_license),
                cx.observe_window_activation(window, |_, window, cx| {
                    if window.is_window_active() {
                        License::refresh(cx);
                        gpui_base::apply_system_reduce_motion(cx);
                    }
                }),
                cx.on_focus_lost(window, |shell, window, cx| shell.focus.focus(window, cx)),
            ],
            layout,
            space: None,
            opening: false,
            bloom: cx.new(|_| GlyphBloom::default()),
            list: ViewCache::default(),
            panels: ViewCache::default(),
            peek: ViewCache::default(),
            last_panel: None,
            lock: None,
            waiting: Vec::new(),
        }
    }

    fn follow_license(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_locked = License::get(cx).is_locked();
        if is_locked == self.lock.is_some() {
            return;
        }
        self.lock = is_locked.then(|| cx.new(|cx| LockScreen::new(window, cx)));
        let focus = match &self.lock {
            Some(lock) => lock.focus_handle(cx),
            None => self.focus.clone(),
        };
        window.defer(cx, move |window, cx| {
            if is_locked {
                window.close_all_dialogs(cx);
            }
            window.focus(&focus, cx);
        });
        cx.notify();
    }

    pub fn context(&self) -> Option<&ShellContext> {
        self.space.as_ref().map(|space| &space.context)
    }

    #[cfg(test)]
    pub(super) fn panes(&self) -> Option<&Entity<super::panes::PaneArea>> {
        self.space.as_ref().map(|space| &space.panes)
    }

    pub fn layout(&self) -> &Entity<ShellLayout> {
        &self.layout
    }

    pub fn set_opening(&mut self, opening: bool, cx: &mut Context<Self>) {
        self.opening = opening;
        if !opening {
            for waiting in self.waiting.drain(..) {
                if waiting.send(()).is_err() {
                    tracing::debug!("nobody waits for the space any more");
                }
            }
        }
        cx.notify();
    }

    pub fn settled(&mut self) -> oneshot::Receiver<()> {
        let (done, settled) = oneshot::channel();
        if self.opening {
            self.waiting.push(done);
        } else if done.send(()).is_err() {
            tracing::debug!("nobody waits for the space any more");
        }
        settled
    }

    pub(super) fn is_opening(&self) -> bool {
        self.opening
    }

    pub(super) fn set_space(
        &mut self,
        space: OpenSpace,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        remember_space(window, Some(space.context.space.clone()), cx);
        self.space = Some(space);
        self.show_sidebar(true, cx);
        window.defer(cx, offer_invite);
        cx.notify();
    }

    pub(super) fn clear_space(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        remember_space(window, None, cx);
        self.space = None;
        self.reset_views();
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn show_sidebar(&self, shown: bool, cx: &mut Context<Self>) {
        self.layout
            .update(cx, |layout, cx| layout.set_sidebar_collapsed(!shown, cx));
    }

    pub(super) fn reset_views(&mut self) {
        self.list = ViewCache::default();
        self.panels = ViewCache::default();
        self.peek = ViewCache::default();
        self.last_panel = None;
    }

    fn columns(&self, window: &Window, cx: &App) -> Columns {
        match self.context() {
            Some(context) => Columns::shown(context, window, cx),
            None => {
                let layout = self.layout.read(cx);
                let is_hidden = layout.sidebar_hidden(window, cx);
                Columns {
                    sidebar: (!is_hidden).then_some(layout.sizes().sidebar_width),
                    ..Columns::default()
                }
            }
        }
    }

    fn render_sidebar(
        &self,
        columns: Columns,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let sidebar = match &self.space {
            Some(space) => kept(space.sidebar.clone(), window),
            None => sidebar_without_space(cx).into_any_element(),
        };
        let target = if columns.sidebar.is_none() { 0. } else { 1. };
        let shown = animate(
            "sidebar",
            target,
            (SPRING_SNAPPY, Curve::SpringSnappy),
            window,
            cx,
        );
        let sizes = self.layout.read(cx).sizes();
        let width = columns.sidebar.unwrap_or(sizes.sidebar_width);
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
                .child(
                    div()
                        .w(width.max(width * shown))
                        .h_full()
                        .child(sidebar.in_sidebar_colors()),
                )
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
        if let Some(lock) = &self.lock {
            return lock.clone().into_any_element();
        }
        let zen = ShellSettings::get(cx).zen;
        let context = self.context().cloned();
        let columns = self.columns(window, cx);
        let collapsed = columns.sidebar.is_none();
        let sidebar = self.render_sidebar(columns, window, cx);
        let panes = self.space.as_ref().map(|space| space.panes.clone());
        let main = match context.as_ref().zip(panes) {
            Some((context, panes)) => self
                .render_main_area(context, panes, columns, window, cx)
                .into_any_element(),
            None => self
                .render_welcome(self.opening, window, cx)
                .into_any_element(),
        };
        let actions = (!zen).then(|| {
            let _palette = (!collapsed).then(|| SidebarPalette::enter(cx));
            self.render_window_actions(window, cx)
        });
        let indexing = self.space.as_ref().filter(|_| !zen).and_then(|space| {
            let indexing = space.indexing.read(cx);
            indexing.is_running().then(|| IndexingNotice {
                progress: indexing.progress().cloned(),
            })
        });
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
            .follows_dragged_files()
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
            .children(actions)
            .children(indexing)
            .children(context.map(|context| context.appearance.clone()))
            .into_any_element()
    }
}

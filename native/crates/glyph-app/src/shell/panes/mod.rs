mod crumb_menus;
mod crumbs;
mod divider;
mod drops;
mod header;
mod strip;
mod tab;
mod tab_menu;
mod title;
mod trail;

use std::collections::HashMap;

use glyph_core::{
    rel_path::is_excalidraw_path,
    workspace::{SplitBranch, SplitDirection, SplitNode, TabId, WorkspaceTab},
};
use gpui::{
    AnyElement, AnyView, App, Context, IntoElement, Pixels, Render, SharedString, Subscription,
    Window, div, prelude::*, px, relative,
};

pub use self::crumb_menus::FolderPicker;
pub(super) use self::header::{FRAME_GAP, header_band};
use self::{divider::PaneDivider, drops::Preview, strip::Strip, title::TitleEdit};
use super::{
    Location, NavigationEvent, Section, ShellContext, ShellSettings,
    columns::Columns,
    empty_state::MainEmptyState,
    registry,
    slots::{ViewCache, ViewKey},
};
use crate::{app::settings, theme::ActiveTheme as _, ui::ResizesPanes as _, ui::WindowDrag as _};

const EMPTY_HEADER: f32 = 40.;

pub struct PaneArea {
    context: ShellContext,
    views: ViewCache<ViewKey>,
    strips: HashMap<String, Strip>,
    title: Option<TitleEdit>,
    preview: Option<Preview>,
    _changes: [Subscription; 5],
}

#[derive(Clone, Copy)]
struct Corners {
    top: bool,
    right: bool,
    bottom: bool,
    left: bool,
}

struct PaneSnapshot {
    id: String,
    tabs: Vec<WorkspaceTab>,
    active: Option<TabId>,
    location: Option<Location>,
    back: bool,
    forward: bool,
}

impl PaneArea {
    pub(super) fn new(context: ShellContext, cx: &mut Context<Self>) -> Self {
        let _changes = [
            cx.subscribe(&context.navigation, Self::follow),
            cx.observe(&context.navigation, |_, _, cx| cx.notify()),
            cx.observe(&context.files, |_, _, cx| cx.notify()),
            cx.observe(&context.layout, |_, _, cx| cx.notify()),
            cx.observe_global::<ShellSettings>(|_, cx| cx.notify()),
        ];
        let mut area = Self {
            context,
            views: ViewCache::default(),
            strips: HashMap::new(),
            title: None,
            preview: None,
            _changes,
        };
        area.follow_strips(cx);
        area
    }

    fn follow(
        &mut self,
        _: gpui::Entity<super::Navigation>,
        event: &NavigationEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            NavigationEvent::Renamed { from, to } => {
                let old = ViewKey::file(from.clone());
                self.views.rename(&old, ViewKey::file(to.clone()));
            }
            NavigationEvent::TabsChanged => {
                self.drop_closed_views(cx);
                self.follow_strips(cx);
            }
            NavigationEvent::Moved(_) => self.title = None,
            NavigationEvent::Opened(_)
            | NavigationEvent::JumpRequested(_)
            | NavigationEvent::LineRequested(_)
            | NavigationEvent::PageRequested(_)
            | NavigationEvent::DatabaseRequested => {}
        }
        cx.notify();
    }

    fn drop_closed_views(&mut self, cx: &mut Context<Self>) {
        let context = &self.context;
        context.saves.finish_typing(cx);
        let open = ViewKey::open_in(context.navigation.read(cx).tabs());
        let unsaved = context.saves.unsaved(cx);
        let is_unsaved = |key: &ViewKey| {
            let path = key.location.file().map(|path| context.absolute(path));
            path.is_some_and(|path| unsaved.iter().any(|file| file.path == path))
        };
        let is_closed =
            |key: &ViewKey| (key.pane.is_some() || key.is_file()) && !open.contains(key);
        let waits = self.views.any(|key| is_closed(key) && is_unsaved(key));
        self.views.retain(|key| !is_closed(key) || is_unsaved(key));
        if !waits {
            return;
        }
        let saved = context.saves.flush(cx);
        cx.spawn(async move |this, cx| {
            if saved.await.is_ok() {
                this.update(cx, |area, cx| area.drop_closed_views(cx)).ok();
            }
        })
        .detach();
    }

    fn snapshot(&self, pane_id: &str, cx: &App) -> PaneSnapshot {
        let pane = self.context.navigation.read(cx).tabs().pane(pane_id);
        PaneSnapshot {
            id: pane_id.to_owned(),
            location: pane.active_tab.and_then(|tab| Location::of(&tab.content)),
            active: pane.active_tab.map(|tab| tab.id),
            tabs: pane.tabs.into_iter().cloned().collect(),
            back: pane.can_go_back,
            forward: pane.can_go_forward,
        }
    }

    fn render_node(
        &mut self,
        node: &SplitNode,
        corners: Corners,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match node {
            SplitNode::Pane { pane_id } => self.render_pane(pane_id, corners, window, cx),
            SplitNode::Split(branch) => self.render_branch(branch, corners, window, cx),
        }
    }

    fn render_branch(
        &mut self,
        branch: &SplitBranch,
        corners: Corners,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_row = branch.direction == SplitDirection::Horizontal;
        let (mut near, mut far) = (corners, corners);
        if is_row {
            near.right = false;
            far.left = false;
        } else {
            near.bottom = false;
            far.top = false;
        }
        let first = self.render_node(&branch.first, near, window, cx);
        let second = self.render_node(&branch.second, far, window, cx);
        let ratio = branch.ratio as f32;
        let child = |content: AnyElement| {
            div()
                .flex()
                .min_w_0()
                .min_h_0()
                .overflow_hidden()
                .child(content)
        };
        let id = SharedString::from(branch.id.clone());
        let resize = self.resizer(&branch.id);
        let divider = PaneDivider::new(id.clone(), branch.direction, branch.ratio, resize.clone());
        div()
            .id(id.clone())
            .flex()
            .when(!is_row, |branch| branch.flex_col())
            .size_full()
            .on_pane_resize(divider.handle(), move |position, size, _, cx| {
                let ratio = if is_row {
                    position.x / size.width
                } else {
                    position.y / size.height
                };
                resize(ratio.into(), cx);
            })
            .child(
                child(first)
                    .flex_none()
                    .map(|first| match branch.direction {
                        SplitDirection::Horizontal => first.w(relative(ratio)).h_full(),
                        SplitDirection::Vertical => first.h(relative(ratio)).w_full(),
                    }),
            )
            .child(divider)
            .child(child(second).flex_1())
            .into_any_element()
    }

    fn resizer(&self, split: &str) -> divider::Resize {
        let (navigation, split) = (self.context.navigation.clone(), split.to_owned());
        std::rc::Rc::new(move |ratio, cx| {
            navigation.update(cx, |navigation, cx| {
                navigation.change(cx, |tabs| tabs.resize_split(&split, ratio));
            });
        })
    }

    fn render_pane(
        &mut self,
        pane_id: &str,
        corners: Corners,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pane = self.snapshot(pane_id, cx);
        let zen = ShellSettings::get(cx).zen;
        let (content, banner) = self.render_content(&pane, window, cx);
        let is_split = matches!(
            self.context.navigation.read(cx).tabs().layout(),
            SplitNode::Split(_)
        );
        let header = if zen || pane.tabs.is_empty() {
            div()
                .id("empty-header")
                .flex_none()
                .h(px(EMPTY_HEADER))
                .when(!is_split, |header| header.drags_window())
                .into_any_element()
        } else {
            self.render_header(&pane, is_split, banner, window, cx)
        };
        let theme = cx.theme();
        let is_blank = content.is_none();
        let surface = if is_blank && !zen {
            theme.colors.bg_canvas
        } else {
            theme.colors.bg_primary
        };
        let corner = if theme.is_framed() {
            theme.radius.lg
        } else {
            px(0.)
        };
        let radius = |shown: bool| if shown { corner } else { px(0.) };
        let content = match content {
            Some(content) => content,
            None => MainEmptyState.into_any_element(),
        };
        let preview = self.render_preview(pane_id, cx);
        let (navigation, id) = (self.context.navigation.clone(), pane_id.to_owned());
        let body = div()
            .id(SharedString::from(pane_id.to_owned()))
            .debug_selector(|| format!("pane:{pane_id}"))
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .bg(surface)
            .rounded_tl(radius(corners.top && corners.left))
            .rounded_tr(radius(corners.top && corners.right))
            .rounded_bl(radius(corners.bottom && corners.left))
            .rounded_br(radius(corners.bottom && corners.right))
            .capture_any_mouse_down(move |_, _, cx| {
                navigation.update(cx, |navigation, cx| navigation.focus_pane(&id, cx));
            })
            .child(header)
            .child(self.over_native_view(&pane, content, cx))
            .children(preview);
        let body = self.follow_drags(body, pane_id, cx);
        self.accept_drops(body, pane_id, cx).into_any_element()
    }

    fn over_native_view(
        &self,
        pane: &PaneSnapshot,
        content: AnyElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_canvas =
            matches!(&pane.location, Some(Location::File(path)) if is_excalidraw_path(path));
        let body = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(content);
        if !is_canvas {
            return body.into_any_element();
        }
        let catcher = div().id("canvas-pane-drops").absolute().inset_0();
        body.child(self.accept_drops(catcher, &pane.id, cx))
            .into_any_element()
    }

    fn render_content(
        &mut self,
        pane: &PaneSnapshot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Option<AnyElement>, Option<AnyView>) {
        let shows_home = pane.location.is_none() && settings(cx).ui.folio_mode;
        let location = match &pane.location {
            Some(location) => location.clone(),
            None if shows_home => Location::Section(Section::AllNotes),
            None => return (None, None),
        };
        let context = ShellContext {
            pane: Some(pane.id.clone().into()),
            ..self.context.clone()
        };
        let view = self
            .views
            .get(ViewKey::new(location.clone(), &pane.id), || {
                registry::location_view(&location, &context, window, cx)
            });
        match (view, &location) {
            (Some(view), Location::Section(section)) => {
                let banner = registry::section_header(*section, &view, cx);
                (Some(view.into_any_element()), banner)
            }
            (Some(view), Location::File(_)) => (Some(view.into_any_element()), None),
            (None, _) if shows_home => (None, None),
            (None, _) => (Some(div().into_any_element()), None),
        }
    }
}

impl Render for PaneArea {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !cx.has_active_drag() {
            self.preview = None;
            for strip in self.strips.values_mut() {
                strip.drag = None;
            }
        }
        let layout = self.context.navigation.read(cx).tabs().layout().clone();
        let corners = Corners {
            top: true,
            right: true,
            bottom: true,
            left: Columns::shown(&self.context, window, cx).list.is_none(),
        };
        let content = self.render_node(&layout, corners, window, cx);
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .child(content)
    }
}

fn tab_width(window: &Window) -> Pixels {
    (window.viewport_size().width * 0.12).clamp(px(96.), px(178.))
}

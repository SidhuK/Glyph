mod crumbs;
mod drag;
mod keyboard;
mod marks;
mod menu;
mod previews;
mod rename;
mod row;

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use gpui::{
    Animation, AnimationExt as _, App, Context, FocusHandle, IntoElement, MouseButton,
    MouseDownEvent, Pixels, Render, ScrollStrategy, SharedString, Size, Subscription, Window, div,
    prelude::*, px, size,
};
use gpui_base::{VirtualListScrollHandle, v_virtual_list};
use gpui_component::scroll::ScrollableElement as _;

pub use drag::DraggedEntry;
pub use marks::extension_badge;
pub use menu::{sort_choices, sort_label, sort_menu};

use self::{drag::DropTarget, previews::Previews, rename::ActiveRename};
use super::{SidebarEmptyState, SidebarView, edge_fade::FADE_HEIGHT, nav_row::ROW_HEIGHT};
use crate::{
    app,
    assets::IconName,
    files::{RowOptions, TreeRow, holder_of},
    shell::{ShellContext, register_sidebar_menu, register_sidebar_view},
    t,
    theme::{
        ActiveTheme as _,
        color::fade,
        motion::{Curve, SPRING_BOUNCY},
    },
    ui::{Menu, show_context_menu},
};

const ROW_GAP: f32 = 2.;
const PREVIEW_ROW: f32 = 41.;
const CRUMBS: f32 = 28.;
const TOP_PADDING: f32 = 4.;
const ENTER_OFFSET: f32 = 10.;

pub(super) fn init(cx: &mut App) {
    register_sidebar_view(SidebarView::Files, cx, |context, window, cx| {
        let context = context.clone();
        cx.new(|cx| FileTree::new(context, window, cx))
    });
    register_sidebar_menu(SidebarView::Files, cx, sort_menu);
}

pub struct FileTree {
    context: ShellContext,
    focused: Option<SharedString>,
    shown_tab: Option<SharedString>,
    rows: Rc<Vec<TreeRow>>,
    scroll: VirtualListScrollHandle,
    handles: HashMap<SharedString, (FocusHandle, Subscription)>,
    previews: Previews,
    rename: Option<ActiveRename>,
    target: Option<DropTarget>,
    dragging: Option<SharedString>,
    is_hovered: bool,
    _changes: [Subscription; 4],
}

impl FileTree {
    pub fn new(context: ShellContext, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let changes = [
            cx.observe(&context.files, |tree, _, cx| {
                tree.previews.forget_changed();
                cx.notify();
            }),
            cx.observe(&context.navigation, |_, _, cx| cx.notify()),
            cx.observe(&context.sidebar, |tree, sidebar, cx| {
                let tab = sidebar.read(cx).folder_tab().cloned();
                if tab != tree.shown_tab {
                    tree.shown_tab.clone_from(&tab);
                    tree.focus_dir(tab, cx);
                }
                cx.notify();
            }),
            cx.subscribe(&context.sidebar, |tree, _, event, cx| {
                if matches!(event, super::SidebarEvent::Reveal(_)) {
                    tree.focus_dir(None, cx);
                }
            }),
        ];
        let tab = context.sidebar.read(cx).folder_tab().cloned();
        let mut tree = Self {
            context,
            focused: None,
            shown_tab: tab.clone(),
            rows: Rc::default(),
            scroll: VirtualListScrollHandle::new(),
            handles: HashMap::new(),
            previews: Previews::default(),
            rename: None,
            target: None,
            dragging: None,
            is_hovered: false,
            _changes: changes,
        };
        tree.focus_dir(tab, cx);
        tree
    }

    fn focus_dir(&mut self, dir: Option<SharedString>, cx: &mut Context<Self>) {
        if let Some(dir) = &dir {
            let dir = dir.to_string();
            self.context
                .files
                .update(cx, |files, cx| files.load(vec![dir], cx));
        }
        if self.focused != dir {
            self.focused = dir;
            self.scroll.base_handle().set_offset(Default::default());
        }
        cx.notify();
    }

    fn root(&self) -> SharedString {
        self.focused.clone().unwrap_or_default()
    }

    fn select_dir(&self, dir: &str, cx: &mut App) {
        if self.context.settings(cx).ui.folio_mode {
            self.context.browse_folder(dir, cx);
        } else {
            let dir = dir.to_owned().into();
            self.context
                .files
                .update(cx, |files, cx| files.select_dir(Some(dir), cx));
        }
    }

    fn enter_dir(&mut self, dir: SharedString, cx: &mut Context<Self>) {
        self.select_dir(&dir, cx);
        self.focus_dir(Some(dir), cx);
    }

    fn exit_dir(&mut self, cx: &mut Context<Self>) {
        self.focus_dir(None, cx);
        if self.shown_tab.is_some() {
            self.context.show_sidebar_view(SidebarView::Files, cx);
        } else {
            self.select_dir("", cx);
        }
    }

    fn visible_rows(&self, cx: &App) -> Option<Vec<TreeRow>> {
        let files = self.context.files.read(cx);
        let hidden: &HashSet<String> = files.archived()?.ok()?;
        let ui = &app::settings(cx).ui;
        let container = files.space_container(cx);
        Some(files.tree().rows(&RowOptions {
            root: self.focused.as_deref().unwrap_or_default(),
            folders_only: ui.folio_mode,
            other_files: ui.show_non_markdown_files,
            hidden,
            flattened: container.as_ref().map(|entry| entry.rel_path.as_str()),
        }))
    }

    fn shows_previews(&self) -> bool {
        self.focused.is_some()
    }

    fn sizes(&self, window: &Window) -> Rc<Vec<Size<Pixels>>> {
        let row = window.rem_size() * ROW_HEIGHT + px(ROW_GAP);
        let crumbs = self.focused.is_some().then_some(px(CRUMBS));
        let rows = self.rows.iter().map(|entry| {
            if self.preview(entry).is_some() {
                px(PREVIEW_ROW)
            } else {
                row
            }
        });
        Rc::new(
            crumbs
                .into_iter()
                .chain(rows)
                .chain([px(FADE_HEIGHT)])
                .map(|height| size(px(0.), height))
                .collect(),
        )
    }

    fn header_rows(&self) -> usize {
        usize::from(self.focused.is_some())
    }

    fn follow_target(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.context.files.read(cx).shown().cloned() else {
            return;
        };
        if let Some(index) = self.rows.iter().position(|row| row.path() == path.as_ref()) {
            self.scroll
                .scroll_to_item(index + self.header_rows(), ScrollStrategy::Top);
            self.context
                .files
                .update(cx, |files, _| files.forget_shown());
        }
    }

    fn render_notice(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let theme = cx.theme();
        let notice = div()
            .px(px(12.))
            .py(px(8.))
            .text_size(theme.scale.text.sm)
            .text_color(theme.colors.text_tertiary);
        match self.context.files.read(cx).archived() {
            None => Some(
                notice
                    .child(t!("noteCollections.loading"))
                    .into_any_element(),
            ),
            Some(Err(error)) => {
                let files = self.context.files.clone();
                let retry = crate::ui::Button::new("retry-archive", t!("noteCollections.retry"))
                    .on_click(move |_, _, cx| {
                        files.update(cx, |files, cx| files.load_archived(cx));
                    });
                Some(
                    notice
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(error.clone())
                        .child(retry)
                        .into_any_element(),
                )
            }
            Some(Ok(_)) => None,
        }
    }

    fn on_background_menu(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        let menu = Menu::new().items(self.context.import_items(&self.root()));
        show_context_menu(menu, event.position, window, cx);
    }

    fn render_list(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let header = self.header_rows();
        let open = self.context.open_path(cx);
        let holder = open.as_deref().and_then(|open| holder_of(&self.rows, open));
        let look = Rc::new(row::RowContext::new(self, open, holder, cx));
        v_virtual_list(
            cx.entity(),
            "file-tree-rows",
            self.sizes(window),
            move |tree, range, window, cx| {
                tree.load_previews(range.clone(), cx);
                range
                    .map(|index| {
                        if index < header {
                            return tree.render_crumbs(cx).into_any_element();
                        }
                        match tree.rows.get(index - header).cloned() {
                            Some(row) => tree.render_row(&row, &look, window, cx),
                            None => div().into_any_element(),
                        }
                    })
                    .collect()
            },
        )
        .track_scroll(&self.scroll)
        .size_full()
    }
}

impl Render for FileTree {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.rows = Rc::new(self.visible_rows(cx).unwrap_or_default());
        self.sync_rename(window, cx);
        self.follow_target(cx);
        if !cx.has_active_drag() {
            self.target = None;
            self.dragging = None;
        }
        let empty = if self.context.settings(cx).ui.folio_mode {
            t!("noteCollections.noFolders")
        } else {
            t!("noteCollections.noFiles")
        };
        let files = self.context.files.read(cx);
        let is_loaded = files.tree().entries(&self.root()).is_some();
        let content = if let Some(notice) = self.render_notice(cx) {
            notice
        } else if self.rows.is_empty() {
            div()
                .flex()
                .flex_col()
                .children(
                    self.focused
                        .is_some()
                        .then(|| div().px(px(8.)).child(self.render_crumbs(cx))),
                )
                .when(is_loaded, |pane| {
                    pane.child(SidebarEmptyState::new(IconName::Folder01Icon, empty))
                })
                .into_any_element()
        } else {
            self.render_list(window, cx).into_any_element()
        };
        let accent = cx.theme().colors.interactive_accent;
        let is_root_target = self.is_target(&self.root());
        let scroll = self.scroll.clone();
        div()
            .id("file-tree")
            .group("file-tree")
            .relative()
            .flex_1()
            .min_h_0()
            .pt(px(TOP_PADDING))
            .when(is_root_target, |pane| pane.bg(fade(accent, 5.)))
            .on_hover(cx.listener(|tree, hovered, _, cx| {
                tree.is_hovered = *hovered;
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::on_background_menu))
            .map(|pane| self.accept_drops(pane, cx))
            .child(content)
            .vertical_scrollbar(&scroll)
            .with_animation(
                "file-tree-enter",
                Animation::new(SPRING_BOUNCY),
                |pane, progress| {
                    pane.top(px(
                        ENTER_OFFSET * (1. - Curve::SpringBouncy.sample(progress))
                    ))
                },
            )
    }
}

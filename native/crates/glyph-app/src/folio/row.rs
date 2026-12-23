use std::sync::Arc;

use glyph_core::{folio::FolioItem, rel_path::display_name_from_path, settings::FolioDetail};
use gpui::{
    AnyElement, App, ClickEvent, Context, Hsla, IntoElement, MouseButton, MouseDownEvent, Pixels,
    Point, Role, SharedString, Window, div, point, prelude::*, px,
};

use super::{pane::FolioPane, row_details::cover_room, rows::ROW_MARGIN, shape::RowShape};
use crate::{
    assets::IconName,
    files::FileMenuPlace,
    notes::Extra,
    sidebar::DraggedEntry,
    t,
    theme::{
        ActiveTheme as _, TextColor,
        color::{fade, mix},
    },
    ui::{
        Hinted as _, Homes as _, HoverFill, HoverFilled as _, IconButton, Named as _, carry,
        keyboard_ring, show_context_menu, shows_focus,
    },
};

const SIDE: f32 = 6.;
const PADDING: f32 = 14.;
const MORE_SIZE: f32 = 24.;
const MENU_OFFSET: f32 = 4.;
const DRAGGED_OPACITY: f32 = 0.45;

pub(super) struct RowState {
    pub path: SharedString,
    pub tone: Option<Hsla>,
    pub is_selected: bool,
    pub is_hovered: bool,
    pub is_pinned: bool,
    pub extra: Extra,
    pub shape: RowShape,
}

impl FolioPane {
    fn state_of(&self, item: &FolioItem, cx: &App) -> RowState {
        let path = SharedString::from(item.note_path.clone());
        let files = self.context.files.read(cx);
        let appearance = files.appearance(&path);
        let color = appearance.and_then(|appearance| appearance.color.as_deref());
        let color = color.and_then(TextColor::from_id);
        let covers = self.covers.read(cx);
        let mut extra = self.extras.read(cx).shown(&path, cx);
        extra.cover = extra
            .cover
            .filter(|cover| self.shows(FolioDetail::Image, cx) && !covers.has_failed(cover));
        extra.tasks = extra
            .tasks
            .filter(|_| self.shows(FolioDetail::TaskProgress, cx));
        RowState {
            tone: color.map(|color| color.resolve(cx.theme())),
            is_selected: self.open.as_ref() == Some(&path),
            is_hovered: self.hovered.as_ref() == Some(&path),
            is_pinned: files.is_pinned(&path),
            extra,
            shape: RowShape::of(item, &self.source, &self.rows.visibility),
            path,
        }
    }

    fn is_lit(&self, index: usize) -> bool {
        self.item(index).is_some_and(|item| {
            let path = Some(item.note_path.as_str());
            self.open.as_deref() == path || self.hovered.as_deref() == path
        })
    }

    pub(super) fn render_row(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(item) = self.item(index).cloned() else {
            return div().into_any_element();
        };
        let state = self.state_of(&item, cx);
        let renaming = self.rename.as_ref();
        let is_renaming = renaming.is_some_and(|rename| rename.path == state.path);
        let content = match item.is_markdown {
            true => self.render_note(&item, &state, is_renaming, cx),
            false => self.render_file(&item, &state, is_renaming, cx),
        };
        let separated = !self.is_lit(index) && !self.is_lit(index + 1);
        let theme = cx.theme();
        let (colors, radius) = (theme.colors, theme.radius.r8);
        let hover = match (state.is_selected, theme.is_dark()) {
            (true, _) => mix(colors.interactive_accent, 12., colors.bg_hover),
            (false, true) => mix(colors.bg_hover, 76., colors.bg_secondary),
            (false, false) => fade(colors.bg_hover, 76.),
        };
        let selected = state.is_selected.then_some(colors.state_selected);
        let height = self.rows.heights.row(state.shape);
        let path = state.path.clone();
        let frame = div()
            .id(path.clone())
            .debug_selector(|| format!("folio-row:{path}"))
            .relative()
            .flex()
            .h(height)
            .px(px(PADDING))
            .rounded(radius)
            .text_color(colors.text_primary)
            .hover_fill(HoverFill::new(hover, radius).resting(selected))
            .homes(
                &path.clone().into(),
                self.dragged.as_ref() == Some(&path),
                DRAGGED_OPACITY,
                cx,
            )
            .when(
                state.is_selected && shows_focus(&self.focus, window),
                |row| row.shadow(vec![keyboard_ring(cx)]),
            )
            .child(content);
        let frame = match is_renaming {
            true => frame.into_any_element(),
            false => self
                .make_active(frame, &item, &state, cx)
                .into_any_element(),
        };
        let hovered = path.clone();
        div()
            .id(SharedString::from(format!("item:{path}")))
            .relative()
            .h(height)
            .px(px(SIDE))
            .on_hover(cx.listener(move |pane, is_hovered: &bool, _, cx| {
                match *is_hovered {
                    true => pane.hovered = Some(hovered.clone()),
                    false if pane.hovered.as_ref() == Some(&hovered) => pane.hovered = None,
                    false => return,
                }
                cx.notify();
            }))
            .child(frame)
            .when(separated, |row| {
                row.child(
                    div()
                        .absolute()
                        .left(px(SIDE))
                        .right(px(SIDE))
                        .bottom_0()
                        .h(px(ROW_MARGIN))
                        .bg(colors.border_light),
                )
            })
            .when(state.is_hovered && !is_renaming, |row| {
                row.child(self.render_more(&item, &state, cx))
            })
            .into_any_element()
    }

    fn make_active(
        &self,
        row: gpui::Stateful<gpui::Div>,
        item: &Arc<FolioItem>,
        state: &RowState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let is_note = item.is_markdown;
        let dragged = DraggedEntry {
            path: state.path.clone(),
            label: display_name_from_path(&item.note_path).to_owned().into(),
            is_dir: false,
        };
        let label = dragged.label.clone();
        let (clicked, pressed, menu) = (state.path.clone(), state.path.clone(), item.clone());
        let pane = cx.weak_entity();
        row.on_click(cx.listener(move |pane, event: &ClickEvent, window, cx| {
            let held = event.modifiers();
            if is_note && (held.platform || held.control || event.click_count() == 2) {
                return pane.context.open_in_new_tab(clicked.clone(), cx);
            }
            pane.open_note(&clicked, window, cx);
        }))
        .on_mouse_down(
            MouseButton::Middle,
            cx.listener(move |pane, _, _, cx| {
                if is_note {
                    pane.context.open_in_new_tab(pressed.clone(), cx);
                }
            }),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |pane, event: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                pane.show_menu(&menu, event.position, window, cx);
            }),
        )
        .on_drag(dragged, move |dragged, grip, window, cx| {
            let path = dragged.path.clone();
            let marked = pane.update(cx, |pane, cx| {
                pane.dragged = Some(path);
                cx.notify();
            });
            if let Err(error) = marked {
                tracing::debug!(%error, "the note list closed during a drag");
            }
            carry(
                dragged.path.clone().into(),
                dragged.ghost(),
                grip,
                window,
                cx,
            )
        })
        .hinted(state.path.clone())
        .named(Role::ListBoxOption, label)
        .aria_selected(state.is_selected)
        .when(state.is_selected, |row| row.aria_active_descendant())
    }

    fn show_menu(
        &self,
        item: &FolioItem,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let place = FileMenuPlace::List {
            status: item.status.clone(),
        };
        let menu = self.context.file_menu(&item.note_path, &place, cx);
        show_context_menu(menu, position, window, cx);
    }

    fn render_more(
        &self,
        item: &Arc<FolioItem>,
        state: &RowState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let top = if state.shape == RowShape::Line {
            9.
        } else {
            8.
        };
        let beside = match state.extra.cover {
            Some(_) => cover_room(state.shape, theme),
            None => px(0.),
        };
        let item = item.clone();
        div()
            .absolute()
            .top(px(top))
            .right(px(SIDE + 10.) + beside)
            .child(
                IconButton::new("folio-note-actions", IconName::MoreHorizontalIcon)
                    .size(px(MORE_SIZE))
                    .icon_size(theme.scale.icon.md)
                    .color(theme.colors.text_tertiary)
                    .hint(t!("folio.noteActions"))
                    .on_click(cx.listener(move |pane, event: &ClickEvent, window, cx| {
                        let below = point(px(0.), px(MENU_OFFSET + MORE_SIZE / 2.));
                        pane.show_menu(&item, event.position() + below, window, cx);
                    })),
            )
    }
}

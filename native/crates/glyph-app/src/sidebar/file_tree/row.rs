use std::rc::Rc;

use glyph_core::api::FileTreeAppearance;
use gpui::{
    AnyElement, App, Context, FontWeight, Hsla, IntoElement, MouseButton, Pixels, Role,
    SharedString, Window, div, prelude::*, px, relative, rems,
};

use super::{
    FileTree,
    drag::DraggedEntry,
    marks::{arming_line, display_label, drop_flash, guides},
};
use crate::{
    assets::IconName,
    files::{FileMenuPlace, TreeRow, file_glyph, kind_label},
    sidebar::nav_row::ROW_HEIGHT,
    theme::{
        ActiveTheme as _, TextColor,
        color::{fade, mix},
        ring,
    },
    ui::{
        FocusRing as _, Glyph, Hinted as _, Homes as _, HoverFill, HoverFilled as _, Icon,
        Named as _, appearance_glyph, carry, show_context_menu, underlined_rename,
    },
};

const PREVIEW_HEIGHT: f32 = 39.;
const INDENT_GAP: f32 = 8.;
pub(super) const ROW_INSET: f32 = 8.;
const ROW_BORDER: f32 = 1.;
const DRAGGED_OPACITY: f32 = 0.34;

pub(super) struct RowContext {
    open: Option<String>,
    holder: Option<String>,
    active_dir: Option<SharedString>,
    pub(super) shows_counts: bool,
    folio: bool,
    dragged: Option<SharedString>,
}

impl RowContext {
    pub fn new(tree: &FileTree, open: Option<String>, holder: Option<String>, cx: &App) -> Self {
        let ui = &tree.context.settings(cx).ui;
        let shown_folder = tree
            .context
            .shown_scope(cx)
            .and_then(|scope| scope.folder().map(SharedString::from));
        let active_dir = if tree.context.browses_notes(cx) {
            shown_folder
        } else {
            tree.context.files.read(cx).active_dir().cloned()
        };
        Self {
            open,
            holder,
            active_dir,
            shows_counts: ui.show_file_tree_folder_counts,
            folio: ui.folio_mode,
            dragged: tree.dragging.clone(),
        }
    }
}

struct RowLook {
    is_active: bool,
    is_strong: bool,
    is_target: bool,
    tone: Option<Hsla>,
    icon: Glyph,
    icon_color: Option<Hsla>,
}

fn tone_of(appearance: Option<&FileTreeAppearance>, cx: &App) -> Option<Hsla> {
    let color = appearance?.color.as_deref()?;
    Some(TextColor::from_id(color)?.resolve(cx.theme()))
}

pub(super) fn indent(depth: usize, cx: &App) -> Pixels {
    (cx.theme().scale.icon.lg + px(INDENT_GAP)) * depth as f32
}

impl FileTree {
    pub(super) fn render_row(
        &mut self,
        row: &TreeRow,
        look: &Rc<RowContext>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let renaming = self
            .rename
            .as_ref()
            .filter(|rename| rename.path == row.path())
            .map(|rename| rename.input.clone());
        let content = match renaming {
            Some(input) => {
                let spacer = (!row.is_dir()).then(|| div().size(cx.theme().scale.icon.lg));
                div()
                    .flex()
                    .h(rems(ROW_HEIGHT))
                    .items_center()
                    .gap(px(8.))
                    .pl(px(ROW_INSET + ROW_BORDER) + indent(row.depth, cx))
                    .pr(px(ROW_INSET + ROW_BORDER))
                    .children(spacer)
                    .child(underlined_rename(&input, cx))
                    .into_any_element()
            }
            None => self.render_entry(row, look, window, cx),
        };
        div()
            .relative()
            .px(px(ROW_INSET))
            .child(content)
            .when(self.is_hovered, |shell| {
                shell.children(guides(row.depth, cx))
            })
            .into_any_element()
    }

    fn look(&self, row: &TreeRow, context: &RowContext, cx: &App) -> RowLook {
        let files = self.context.files.read(cx);
        let path = row.path();
        let appearance = files.appearance(path);
        let tone = tone_of(appearance, cx);
        let theme = cx.theme();
        let picked = appearance
            .and_then(|appearance| appearance.icon.as_deref())
            .and_then(appearance_glyph);
        let (default, kind_color) = if row.is_dir() {
            let icon = if files.tree().is_expanded(path) {
                IconName::Folder03Icon
            } else {
                IconName::Folder01Icon
            };
            (icon, None)
        } else {
            file_glyph(path, theme)
        };
        let is_active = if row.is_dir() {
            let nothing_open = context.folio || context.open.is_none();
            nothing_open && context.active_dir.as_deref() == Some(path)
        } else {
            context.open.as_deref() == Some(path)
        };
        RowLook {
            is_active,
            is_strong: context.holder.as_deref() == Some(path),
            is_target: self.is_target(path),
            tone,
            icon_color: tone.or(kind_color.filter(|_| picked.is_none())),
            icon: picked.unwrap_or_else(|| Icon::new(default).into()),
        }
    }

    fn render_entry(
        &mut self,
        row: &TreeRow,
        context: &Rc<RowContext>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let look = self.look(row, context, cx);
        let handle = self.handle_for(row.path(), window, cx);
        let preview = self.preview(row);
        let path = SharedString::from(row.path().to_owned());
        let is_dir = row.is_dir();
        let label = display_label(row);
        let title = if is_dir {
            path.clone()
        } else {
            format!("{path} ({})", kind_label(&row.entry)).into()
        };
        let trailing = if is_dir {
            self.render_dir_actions(&path, &label, context, cx)
        } else {
            self.render_file_marks(row, look.tone, cx)
        };
        let is_arming = is_dir && self.is_arming(&path);
        let is_dropped = self.context.files.read(cx).dropped() == Some(&path);
        let theme = cx.theme();
        let colors = theme.colors;
        let primary = colors.text_primary;
        let accent = colors.interactive_accent;
        let resting = if look.is_active || look.is_strong {
            primary
        } else {
            theme.sidebar_label
        };
        let name_color = look
            .tone
            .map_or(resting, |tone| mix(tone, 55., colors.text_primary));
        let is_lit = look.is_active || look.is_strong;
        let icon_color = match (look.icon_color, is_arming, is_lit) {
            (_, true, _) => accent,
            (Some(color), _, _) => color,
            (None, _, true) => primary,
            (None, _, false) => colors.text_secondary,
        };
        let hover = if look.is_active {
            mix(accent, 12., colors.bg_hover)
        } else {
            colors.bg_hover
        };
        let selected = look.is_active.then_some(colors.state_selected);
        let is_open = self.context.files.read(cx).tree().is_expanded(&path);
        let has_tone = look.tone.is_some();
        let has_icon_color = look.icon_color.is_some();
        let dragged = DraggedEntry {
            path: path.clone(),
            label: label.clone(),
            is_dir,
        };
        let (clicked, keyed, menu) = (path.clone(), path.clone(), path.clone());
        div()
            .id(path.clone())
            .group("tree-row")
            .debug_selector(|| format!("tree-row:{path}"))
            .named(Role::TreeItem, label.clone())
            .aria_level(row.depth + 1)
            .aria_selected(look.is_active)
            .when(is_dir, |element| element.aria_expanded(is_open))
            .track_focus(&handle)
            .relative()
            .flex()
            .min_w_0()
            .h(rems(ROW_HEIGHT))
            .when(preview.is_some(), |row| row.h(px(PREVIEW_HEIGHT)))
            .items_center()
            .gap(px(8.))
            .pl(px(ROW_INSET + ROW_BORDER) + indent(row.depth, cx))
            .pr(px(ROW_INSET + ROW_BORDER))
            .rounded(theme.radius.r8)
            .text_size(theme.scale.text.base)
            .text_color(name_color)
            .when(look.is_target, |row| {
                row.bg(fade(accent, 18.))
                    .shadow(vec![ring(1., fade(accent, 34.)).inset()])
            })
            .hover(move |style| {
                if has_tone {
                    style
                } else {
                    style.text_color(primary)
                }
            })
            .inner_focus_ring(cx)
            .hover_fill(HoverFill::new(hover, theme.radius.r8).resting(selected))
            .child(
                div()
                    .flex_none()
                    .text_color(icon_color)
                    .when(!has_icon_color, |icon| {
                        icon.group_hover("tree-row", move |style| style.text_color(primary))
                    })
                    .child(look.icon.size(theme.scale.icon.lg)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .when(look.is_active, |name| name.font_weight(FontWeight::MEDIUM))
                            .when(look.is_strong, |name| {
                                name.font_weight(FontWeight::SEMIBOLD)
                            })
                            .child(label),
                    )
                    .children(preview.map(|preview| {
                        div()
                            .truncate()
                            .text_size(theme.scale.text.xs)
                            .line_height(relative(1.2))
                            .text_color(colors.text_tertiary)
                            .child(preview)
                    })),
            )
            .children(trailing)
            .when(is_arming, |row| row.child(arming_line(accent)))
            .when(is_dropped, |row| {
                row.child(drop_flash(accent, theme.radius.r8))
            })
            .on_click(cx.listener(move |tree, _, _, cx| {
                tree.on_row_click(&clicked, is_dir, cx);
            }))
            .on_key_down(cx.listener(move |tree, event, window, cx| {
                tree.on_row_key(&keyed, is_dir, event, window, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |tree, event: &gpui::MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    let menu = if is_dir {
                        tree.context.folder_menu(&menu, cx)
                    } else {
                        tree.context.file_menu(&menu, &FileMenuPlace::Tree, cx)
                    };
                    show_context_menu(menu, event.position, window, cx);
                }),
            )
            .on_drag(dragged, {
                let tree = cx.weak_entity();
                move |dragged, grip, window, cx| {
                    let path = dragged.path.clone();
                    let marked = tree.update(cx, |tree, cx| {
                        tree.dragging = Some(path);
                        cx.notify();
                    });
                    if let Err(error) = marked {
                        tracing::debug!(%error, "the file tree closed during a drag");
                    }
                    carry(
                        dragged.path.clone().into(),
                        dragged.ghost(),
                        grip,
                        window,
                        cx,
                    )
                }
            })
            .homes(
                &path.clone().into(),
                context.dragged.as_ref() == Some(&path),
                DRAGGED_OPACITY,
                cx,
            )
            .hinted(title)
            .into_any_element()
    }

    fn on_row_click(&mut self, path: &SharedString, is_dir: bool, cx: &mut Context<Self>) {
        if !is_dir {
            return self.context.open_file(path.clone(), cx);
        }
        self.select_dir(path, cx);
        self.context
            .files
            .update(cx, |files, cx| files.toggle_dir(path, cx));
    }
}

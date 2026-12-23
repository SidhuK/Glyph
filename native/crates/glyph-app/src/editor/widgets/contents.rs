use gpui::{
    App, Bounds, ElementId, Entity, FontWeight, IntoElement, MouseButton, Pixels, SharedString,
    Window, div, point, prelude::*, px, size,
};
use markraft_core::Change;
use markraft_core::commands::changes_spec;
use markraft_gpui::{EditorView, Widget};

use super::{Frame, apply};
use crate::{
    editor::{
        note::NoteEditor,
        present::{BlockKind, Facts, Heading},
    },
    t,
    theme::Theme,
    ui::{ConfirmDialog, Hinted as _, HoverFill, HoverFilled as _},
};

const PADDING_Y: Pixels = px(12.);
const BORDER: Pixels = px(1.);
const HEADER: Pixels = px(22.);
const HEADER_GAP: Pixels = px(8.);
const ROW_GAP: Pixels = px(2.);
const ROW_PADDING: Pixels = px(2.);

fn row_height(theme: &Theme) -> Pixels {
    theme.scale.leading(theme.scale.text.sm, 1.35) + ROW_PADDING * 2.
}

pub fn height(facts: &Facts) -> Pixels {
    let count = facts.headings().len();
    let theme = &facts.theme;
    let body = if count == 0 {
        theme.scale.leading(theme.scale.text.sm, 1.5)
    } else {
        row_height(theme) * count as f32 + ROW_GAP * (count - 1) as f32
    };
    (BORDER + PADDING_Y) * 2. + HEADER + HEADER_GAP + body
}

fn inset(level: usize) -> Pixels {
    match level {
        1 => px(6.),
        2 => px(18.),
        3 => px(22.),
        _ => px(30.),
    }
}

fn confirm_removal(view: Entity<EditorView>, from: usize, window: &mut Window, cx: &mut App) {
    ConfirmDialog {
        title: t!("editor:inlineToc.remove"),
        description: t!("editor:inlineToc.confirm"),
        confirm: t!("editor:inlineToc.confirmAction"),
        destructive: true,
    }
    .open(window, cx, move |_, cx| {
        apply(&view, cx, |view| {
            let state = view.state();
            let node = state.doc().node_at(from - 1)?;
            let change = Change::delete(from - 1, from - 1 + node.node_size());
            changes_spec(state, vec![change], "delete.block")
        });
    });
}

fn row(heading: Heading, note: Entity<NoteEditor>, theme: &Theme) -> impl IntoElement {
    let hover = (theme.colors.bg_hover, theme.colors.text_primary);
    let title = SharedString::from(heading.title);
    div()
        .id(ElementId::from(("toc-row", heading.before)))
        .flex_none()
        .w_full()
        .h(row_height(theme))
        .py(ROW_PADDING)
        .pr(px(6.))
        .pl(inset(heading.level))
        .rounded(theme.radius.sm)
        .truncate()
        .text_color(theme.colors.text_secondary)
        .text_size(theme.scale.text.sm)
        .line_height(theme.scale.leading(theme.scale.text.sm, 1.35))
        .cursor_pointer()
        .hover_fill(HoverFill::new(hover.0, theme.radius.sm))
        .hover(move |style| style.text_color(hover.1))
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .on_click(move |_, window, cx| {
            note.update(cx, |note, cx| {
                note.jump_to_heading(heading.before, window, cx)
            });
        })
        .child(title)
}

fn card(frame: &Frame<'_>, from: usize) -> impl IntoElement {
    let theme = &frame.facts.theme;
    let colors = theme.colors;
    let headings = frame.facts.headings();
    let view = frame.view.clone();
    div()
        .size_full()
        .flex()
        .flex_col()
        .py(PADDING_Y)
        .px(px(8.))
        .border(BORDER)
        .border_color(colors.border_light)
        .rounded(theme.radius.md)
        .font_family(frame.facts.metrics.font.clone())
        .block_mouse_except_scroll()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .h(HEADER)
                .mb(HEADER_GAP)
                .pl(px(6.))
                .child(
                    div()
                        .text_color(colors.text_secondary)
                        .text_size(theme.scale.text.xs)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(t!("editor:slash.tableOfContents.title")),
                )
                .child(
                    div()
                        .id(("toc-remove", from))
                        .size(HEADER)
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(theme.radius.sm)
                        .text_color(colors.text_tertiary)
                        .text_size(theme.scale.text.base)
                        .cursor_pointer()
                        .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.sm))
                        .hover(move |style| style.text_color(colors.text_primary))
                        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                        .on_click(move |_, window, cx| {
                            confirm_removal(view.clone(), from, window, cx);
                        })
                        .child("×")
                        .hinted(t!("editor:inlineToc.remove")),
                ),
        )
        .when(headings.is_empty(), |card| {
            card.child(
                div()
                    .text_color(colors.text_tertiary)
                    .text_size(theme.scale.text.sm)
                    .child(t!("editor:inlineToc.empty")),
            )
        })
        .child(
            div().flex().flex_col().gap(ROW_GAP).children(
                headings
                    .iter()
                    .map(|heading| row(heading.clone(), frame.note.clone(), theme)),
            ),
        )
}

pub fn cards(frame: &Frame<'_>) -> Vec<Widget> {
    let facts = frame.facts;
    let shown = frame.lines.iter().filter_map(|line| {
        let own = facts.flow(line.index)?.own();
        if own.kind != BlockKind::Toc || facts.touches_line(line.index) {
            return None;
        }
        let left = frame.column.left() + own.left;
        let width = frame.column.right() - own.right - left;
        Some(Widget {
            bounds: Bounds::new(
                point(left, line.text.top()),
                size(width, line.text.size.height),
            ),
            element: card(frame, line.from).into_any_element(),
        })
    });
    shown.collect()
}

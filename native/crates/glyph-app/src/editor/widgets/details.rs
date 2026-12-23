use gpui::{
    App, Bounds, FontWeight, IntoElement as _, MouseButton, Pixels, SharedString, Window, div,
    point, prelude::*, px, size,
};
use markraft_core::commands::changes_spec;
use markraft_core::{Change, EditorState, Fragment, Selection, Slice, TransactionSpec};
use markraft_gpui::{PlacedLine, Widget};

use super::{Excerpts, Frame};
use crate::editor::present::{BlockKind, Facts, Level, with_details_open};

const BODY_GAP: Pixels = px(8.);

pub fn set_details_open(state: &EditorState, from: usize, open: bool) -> Option<TransactionSpec> {
    let before = from.checked_sub(1)?;
    let node = state.doc().node_at(before)?;
    let to = before + node.node_size() - 1;
    let source = state
        .doc()
        .text_between(state.schema(), from, to, None, None);
    let changed = with_details_open(&source, open)?;
    let slice = Slice::from_fragment(Fragment::from_node(state.schema().text(&changed)));
    let change = Change::replace(from, to, slice);
    changes_spec(state, vec![change], "format.block")
}

pub fn summary(frame: &Frame<'_>, line: &PlacedLine, own: &Level) -> Option<Widget> {
    let details = frame.facts.details(line.index)?;
    let theme = &frame.facts.theme;
    let left = frame.column.left() + own.text_left;
    let width = frame.column.right() - own.right - left;
    let view = frame.view.clone();
    let focus = frame.view.clone();
    let (from, editable) = (line.from, frame.facts.is_editing());
    let element = div()
        .id(("details-summary", from))
        .size_full()
        .truncate()
        .font_family(frame.facts.metrics.font.clone())
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(own.size)
        .line_height(own.line_height)
        .text_color(theme.colors.text_primary)
        .block_mouse_except_scroll()
        .child(details.summary.clone())
        .when(editable, |summary| {
            summary
                .cursor_text()
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    window.prevent_default();
                    let handle = gpui::Focusable::focus_handle(focus.read(cx), cx);
                    window.focus(&handle, cx);
                    place_caret(&view, from, cx);
                })
        });
    Some(Widget {
        bounds: Bounds::new(point(left, line.text.top()), size(width, own.line_height)),
        element: element.into_any_element(),
    })
}

fn place_caret(view: &gpui::Entity<markraft_gpui::EditorView>, at: usize, cx: &mut App) {
    view.update(cx, |view, cx| {
        let spec = TransactionSpec::new().selection(Selection::cursor(at));
        view.dispatch([spec], cx);
    });
}

pub fn height(facts: &Facts, index: usize, excerpts: &Excerpts) -> Option<Pixels> {
    let details = facts.details(index)?;
    let line = facts.metrics.line_height;
    if !details.open || details.body.is_empty() {
        return Some(line);
    }
    Some(line + BODY_GAP + excerpts.height(&details.body, facts))
}

pub fn bodies(
    frame: &Frame<'_>,
    excerpts: &Excerpts,
    window: &mut Window,
    cx: &mut App,
) -> Vec<Widget> {
    let mut widgets = Vec::new();
    for line in frame.lines {
        let facts = frame.facts;
        let Some(own) = facts.flow(line.index).map(|flow| *flow.own()) else {
            continue;
        };
        if own.kind != BlockKind::WholeDetails || facts.touches_line(line.index) {
            continue;
        }
        let Some(details) = facts.details(line.index).filter(|details| details.open) else {
            continue;
        };
        if details.body.is_empty() {
            continue;
        }
        let element = match excerpts.view(&details.body, frame, window, cx) {
            Ok(view) => div().size_full().child(view),
            Err(error) => div().child(SharedString::from(error)),
        };
        let left = frame.column.left() + own.text_left;
        let top = line.text.top() + facts.metrics.line_height + BODY_GAP;
        widgets.push(Widget {
            bounds: Bounds::new(
                point(left, top),
                size(
                    frame.column.right() - own.right - left,
                    (line.text.bottom() - top).max(px(0.)),
                ),
            ),
            element: element.into_any_element(),
        });
    }
    widgets
}

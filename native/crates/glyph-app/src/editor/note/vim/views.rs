use gpui::{Context, Pixels, px};
use markraft_gpui::EditorView;

use super::NoteEditor;
use crate::editor::{
    raw::{Spot, spot_at},
    vim::{Place, VIM, View},
};

fn head_line(view: &EditorView) -> usize {
    let state = view.state();
    let head = state.selection().head(state.doc());
    spot_at(&view.projection(), head).line
}

fn line_near(view: &EditorView, offset: Pixels) -> usize {
    let lines: Vec<usize> = (0..view.projection().lines().len()).collect();
    lines
        .partition_point(|line| view.line_top(*line) <= offset)
        .saturating_sub(1)
}

fn row_height(view: &EditorView) -> Pixels {
    let state = view.state();
    let head = state.selection().head(state.doc());
    let bounds = view.caret_bounds(head);
    bounds
        .map_or(px(24.), |bounds| bounds.size.height)
        .max(px(8.))
}

impl NoteEditor {
    pub(super) fn vim_view(&mut self, asked: View, count: Option<usize>, cx: &mut Context<Self>) {
        let Some(view) = self.view.clone() else {
            return;
        };
        let state = self.vim.state.clone();
        let extends = state.mode().is_visual();
        let times = count.unwrap_or(1).max(1);
        view.update(cx, |view, cx| {
            let (top, height) = (view.scroll_offset(), view.visible_height());
            let row = row_height(view);
            let (page, down) = match asked {
                View::Rows(rows) => {
                    let rows = rows * isize::try_from(times).unwrap_or(1);
                    view.as_extension(
                        VIM,
                        |ecx| {
                            ecx.move_visual_rows(rows, extends);
                            state.follow_caret(ecx);
                        },
                        cx,
                    );
                    return;
                }
                View::RowEdge { end } => {
                    view.as_extension(
                        VIM,
                        |ecx| {
                            ecx.move_visual_line_edge(end, extends);
                            state.follow_caret(ecx);
                        },
                        cx,
                    );
                    return;
                }
                View::HalfPage { down } => {
                    let step = count.map_or(height / 2., |rows| row * rows as f32);
                    (step, down)
                }
                View::Page { down } => ((height - row * 2.).max(row) * times as f32, down),
                View::Scroll { down } => {
                    let step = row * times as f32;
                    let offset = if down { top + step } else { top - step };
                    view.set_scroll_offset(offset, cx);
                    let line = head_line(view);
                    let first = line_near(view, offset) + 1;
                    let last = line_near(view, offset + height - row);
                    if !extends && !(first..=last.max(first)).contains(&line) {
                        let line = line.clamp(first, last.max(first));
                        view.as_extension(VIM, |ecx| state.place(Spot::new(line, 0), ecx), cx);
                        view.set_scroll_offset(offset, cx);
                    }
                    return;
                }
                View::Bring { place, first_text } => {
                    let line = count.map_or_else(|| head_line(view), |line| line - 1);
                    if first_text || count.is_some() {
                        view.as_extension(VIM, |ecx| state.go_to(line, ecx), cx);
                    }
                    let start = view.line_top(line);
                    let offset = match place {
                        Place::Top => start - row / 2.,
                        Place::Middle => start - (height - row) / 2.,
                        Place::Bottom => start - height + row * 1.5,
                    };
                    view.set_scroll_offset(offset, cx);
                    return;
                }
                View::Go(place) => {
                    let first = line_near(view, top + row / 2.);
                    let last = line_near(view, top + height - row);
                    let line = match place {
                        Place::Top => (first + times - 1).min(last),
                        Place::Middle => line_near(view, top + height / 2.),
                        Place::Bottom => (last + 1).saturating_sub(times).max(first),
                    };
                    view.as_extension(VIM, |ecx| state.go_to(line, ecx), cx);
                    return;
                }
            };
            let line = head_line(view);
            let from = view.line_top(line);
            let limit = (view.content_height().unwrap_or(height) - height).max(px(0.));
            let (offset, wanted) = match down {
                true => ((top + page).min(limit), from + page),
                false => ((top - page).max(px(0.)), from - page),
            };
            let target = line_near(view, wanted);
            let target = match down {
                true => target.max(line + 1),
                false => target.min(line.saturating_sub(1)),
            };
            view.as_extension(VIM, |ecx| state.go_to(target, ecx), cx);
            view.set_scroll_offset(offset, cx);
        });
    }
}

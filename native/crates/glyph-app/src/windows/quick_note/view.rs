use gpui::{
    Context, FocusHandle, Focusable, IntoElement, KeyDownEvent, PathBuilder, Pixels, Render,
    Window, canvas, div, point, prelude::*, px,
};

use super::{
    Kind, QuickNote,
    tuck::{Tuck, TuckFrame},
};
use crate::{
    theme::{ActiveTheme as _, color::fade},
    ui::FollowsDraggedFiles as _,
};

const RADIUS: f32 = 20.;
const CHECK: f32 = 36.;
const CHECK_VIEW: f32 = 24.;
const CHECK_STROKE: f32 = 2.2;
const CHECK_POINTS: [(f32, f32); 3] = [(6., 12.5), (10., 16.5), (18., 7.5)];
const LEAVES_BY: f32 = 4.;
const TASK_HEIGHT: f32 = 290.;
const TEXT_INSET: f32 = 25.;

fn distance(from: (f32, f32), to: (f32, f32)) -> f32 {
    (to.0 - from.0).hypot(to.1 - from.1)
}

fn drawn_check(share: f32) -> Vec<(f32, f32)> {
    let lengths: Vec<f32> = CHECK_POINTS
        .windows(2)
        .map(|pair| distance(pair[0], pair[1]))
        .collect();
    let mut left = lengths.iter().sum::<f32>() * share;
    let mut points = vec![CHECK_POINTS[0]];
    for (pair, length) in CHECK_POINTS.windows(2).zip(lengths) {
        if left <= 0. {
            break;
        }
        let part = (left / length).min(1.);
        points.push((
            pair[0].0 + (pair[1].0 - pair[0].0) * part,
            pair[0].1 + (pair[1].1 - pair[0].1) * part,
        ));
        left -= length;
    }
    points
}

impl Focusable for QuickNote {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl QuickNote {
    fn check(&self, frame: TuckFrame, cx: &Context<Self>) -> impl IntoElement + use<> {
        let color = cx.theme().colors.status_success_fg.opacity(frame.check);
        let mark = canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let scale = bounds.size.width / CHECK_VIEW;
                let place = |(x, y): (f32, f32)| bounds.origin + point(scale * x, scale * y);
                let mut path = PathBuilder::stroke(scale * CHECK_STROKE);
                let points = drawn_check(frame.drawn);
                path.move_to(place(points[0]));
                for next in &points[1..] {
                    path.line_to(place(*next));
                }
                match path.build() {
                    Ok(path) => window.paint_path(path, color),
                    Err(error) => tracing::warn!(%error, "the check mark was not drawn"),
                }
            },
        );
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(mark.size(px(CHECK)))
    }

    fn fit(&mut self, chrome: Pixels, window: &mut Window, cx: &mut Context<Self>) {
        let content = match self.kind {
            Kind::Task => Some(px(TASK_HEIGHT)),
            Kind::Note => {
                let view = self.editor.read(cx).view().cloned();
                view.and_then(|view| view.read(cx).content_height())
            }
        };
        if let Some(content) = content {
            self.frame.fit(chrome + content, window, cx);
        }
    }

    fn render_body(&self, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        if self.kind == Kind::Note {
            return div()
                .size_full()
                .follows_dragged_files()
                .px(px(TEXT_INSET))
                .child(self.editor.clone())
                .into_any_element();
        }
        let (texts, chips) = self.fields.update(cx, |fields, cx| {
            (fields.render_texts(cx), fields.render_chips(window, cx))
        });
        div()
            .id("quick-note-task")
            .flex()
            .flex_col()
            .size_full()
            .gap(px(2.))
            .pt(px(4.))
            .px(px(24.))
            .pb(px(12.))
            .overflow_y_scroll()
            .children(texts)
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .mt(px(8.))
                    .children(chips),
            )
            .into_any_element()
    }
}

impl Render for QuickNote {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame = self.tuck.map_or(TuckFrame::REST, Tuck::frame);
        if self.tuck.is_some() {
            window.request_animation_frame();
        }
        let header = self.render_header(frame.crumb, cx).into_any_element();
        let footer = self.render_footer(cx).into_any_element();
        let body = self.render_body(window, cx);
        let note = cx.entity();
        let measure = canvas(
            move |bounds, window, cx| {
                let chrome = window.viewport_size().height - bounds.size.height;
                window.defer(cx, move |window, cx| {
                    note.update(cx, |note, cx| note.fit(chrome, window, cx));
                });
            },
            |_, (), _, _| {},
        );
        let check = self.tuck.map(|_| self.check(frame, cx));
        let theme = cx.theme();
        let colors = theme.colors;
        let border = match window.is_window_active() {
            true => colors.border_default,
            false => fade(colors.border_default, 34.),
        };
        div()
            .id("quick-note")
            .debug_selector(|| "quick-note".into())
            .track_focus(&self.focus)
            .relative()
            .top(px((1. - frame.window) * LEAVES_BY))
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .opacity(frame.window)
            .rounded(px(RADIUS))
            .border_1()
            .border_color(border)
            .bg(fade(colors.bg_primary, 94.))
            .text_color(colors.text_primary)
            .text_size(theme.scale.text.base)
            .capture_any_mouse_down(cx.listener(|note, _, _, cx| note.stop_tucking(cx)))
            .on_key_down(cx.listener(|note, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    note.dismiss(window, cx);
                }
            }))
            .child(header)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .opacity(frame.content)
                    .child(measure.absolute().inset_0())
                    .child(body),
            )
            .child(div().opacity(frame.content).child(footer))
            .children(check)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_check_mark_is_drawn_from_its_first_point() {
        assert_eq!(drawn_check(0.).len(), 1);
        assert_eq!(drawn_check(0.2).len(), 2);
        let (x, y) = drawn_check(1.)[2];
        assert!((x - CHECK_POINTS[2].0).abs() < 0.01 && (y - CHECK_POINTS[2].1).abs() < 0.01);
    }
}

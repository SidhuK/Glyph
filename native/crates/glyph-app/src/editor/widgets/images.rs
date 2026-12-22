use gpui::{
    AnyElement, App, Bounds, CursorStyle, Entity, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, SharedString, Window, canvas, div, hsla, point, prelude::*, px,
};
use markraft_gpui::Widget;

use super::Frame;
use crate::{
    editor::{edits::resize_image, note::NoteEditor},
    theme::Theme,
};

const HANDLE: Pixels = px(12.);
const LEAST: f32 = 48.;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Drag {
    from: Pixels,
    width: f32,
    ratio: f32,
    leftward: bool,
    most: f32,
}

impl Drag {
    fn size_at(&self, x: Pixels) -> (u32, u32) {
        let moved = f32::from(x - self.from) * if self.leftward { -1. } else { 1. };
        let least = LEAST.max(LEAST / self.ratio).min(self.most);
        let width = (self.width + moved).clamp(least, self.most);
        let height = (width * self.ratio).max(1.);
        (width.round() as u32, height.round() as u32)
    }
}

type Held = Entity<Option<Drag>>;

fn follow(held: Held, note: Entity<NoteEditor>, at: usize) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let (moved, ended) = (held.clone(), held.clone());
            let resized = note.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, _, _, cx| {
                let Some(drag) = *moved.read(cx) else {
                    return;
                };
                if event.pressed_button != Some(MouseButton::Left) {
                    finish(&moved, &resized, cx);
                    return;
                }
                let (width, height) = drag.size_at(event.position.x);
                resized.update(cx, |note, cx| {
                    note.apply(cx, |state| resize_image(state, at, width, height));
                });
            });
            window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| finish(&ended, &note, cx));
        },
    )
    .absolute()
    .size_0()
}

fn finish(held: &Held, note: &Entity<NoteEditor>, cx: &mut App) {
    if held.read(cx).is_none() {
        return;
    }
    held.update(cx, |held, _| *held = None);
    note.update(cx, |note, cx| {
        note.edit_view(cx, |view, _| view.end_undo_group());
        cx.notify();
    });
}

struct Corner {
    top: bool,
    left: bool,
}

const CORNERS: [Corner; 4] = [
    Corner {
        top: true,
        left: true,
    },
    Corner {
        top: true,
        left: false,
    },
    Corner {
        top: false,
        left: true,
    },
    Corner {
        top: false,
        left: false,
    },
];

fn handle(
    theme: &Theme,
    corner: &Corner,
    group: SharedString,
    shown: bool,
    begin: impl Fn(&MouseDownEvent, &mut App) + 'static,
) -> AnyElement {
    let outside = -HANDLE / 2.;
    let cursor = if corner.top == corner.left {
        CursorStyle::ResizeUpLeftDownRight
    } else {
        CursorStyle::ResizeUpRightDownLeft
    };
    div()
        .absolute()
        .size(HANDLE)
        .map(|dot| {
            if corner.top {
                dot.top(outside)
            } else {
                dot.bottom(outside)
            }
        })
        .map(|dot| {
            if corner.left {
                dot.left(outside)
            } else {
                dot.right(outside)
            }
        })
        .rounded_full()
        .border_2()
        .border_color(theme.colors.bg_primary)
        .bg(theme.colors.interactive_accent)
        .shadow(vec![gpui::BoxShadow {
            color: hsla(0., 0., 0., 0.28),
            offset: point(px(0.), px(1.)),
            blur_radius: px(3.),
            spread_radius: px(0.),
            inset: false,
        }])
        .cursor(cursor)
        .block_mouse_except_scroll()
        .when(!shown, |dot| {
            dot.invisible()
                .group_hover(group, |style| style.visible())
                .hover(|style| style.visible())
        })
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            window.prevent_default();
            begin(event, cx);
        })
        .into_any_element()
}

fn frame_of(
    frame: &Frame<'_>,
    at: usize,
    bounds: Bounds<Pixels>,
    held: Held,
    dragging: bool,
) -> Widget {
    let group = SharedString::from(format!("image-{at}"));
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let most = f32::from(frame.column.right() - bounds.left()).max(LEAST);
    let corners = CORNERS.iter().map(|corner| {
        let (held, note, leftward) = (held.clone(), frame.note.clone(), corner.left);
        handle(
            &frame.facts.theme,
            corner,
            group.clone(),
            dragging,
            move |event, cx| {
                let drag = Drag {
                    from: event.position.x,
                    width,
                    ratio: height / width,
                    leftward,
                    most,
                };
                held.update(cx, |held, _| *held = Some(drag));
                note.update(cx, |note, cx| {
                    note.edit_view(cx, |view, _| view.begin_undo_group());
                    cx.notify();
                });
            },
        )
    });
    Widget {
        bounds,
        element: div()
            .id(("image", at))
            .group(group.clone())
            .relative()
            .size_full()
            .children(corners)
            .when(dragging, |this| {
                this.child(follow(held.clone(), frame.note.clone(), at))
            })
            .into_any_element(),
    }
}

pub fn handles(frame: &Frame<'_>, window: &mut Window, cx: &mut App) -> Vec<Widget> {
    if !frame.facts.is_editing() {
        return Vec::new();
    }
    let mut widgets = Vec::new();
    let types = crate::editor::text::markdown::types();
    let placed = frame.lines.iter().flat_map(|line| &line.pictures);
    for (at, bounds) in placed.copied() {
        let node = frame.view.read(cx).doc().node_at(at);
        if node.is_none_or(|node| Some(node.type_id()) != types.image) {
            continue;
        }
        let held: Held = window.use_keyed_state(("image-drag", at), cx, |_, _| None);
        let dragging = held.read(cx).is_some();
        widgets.push(frame_of(frame, at, bounds, held, dragging));
    }
    widgets
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corner_keeps_the_proportions_and_the_limits() {
        let drag = Drag {
            from: px(400.),
            width: 200.,
            ratio: 0.5,
            leftward: false,
            most: 600.,
        };
        assert_eq!(drag.size_at(px(450.)), (250, 125));
        assert_eq!(drag.size_at(px(0.)), (96, 48));
        assert_eq!(drag.size_at(px(2000.)), (600, 300));
        let left = Drag {
            leftward: true,
            ..drag
        };
        assert_eq!(left.size_at(px(350.)), (250, 125));
    }
}

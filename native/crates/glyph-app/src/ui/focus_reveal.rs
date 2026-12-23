use gpui::{
    App, Bounds, ElementId, FocusHandle, InteractiveElement, IntoElement, ParentElement, Pixels,
    Point, ScrollHandle, Styled, Window, canvas, point, px,
};

const MARGIN: f32 = 28.;

struct Contents {
    handle: FocusHandle,
    has_focus: bool,
}

pub trait RevealsFocus: InteractiveElement + ParentElement + Styled + Sized {
    fn reveals_focus(self, id: impl Into<ElementId>, window: &mut Window, cx: &mut App) -> Self {
        let id = ElementId::from((id.into(), "focus"));
        let contents = window.use_keyed_state(id, cx, |_, cx| Contents {
            handle: cx.focus_handle(),
            has_focus: false,
        });
        let handle = contents.read(cx).handle.clone();
        let marker = canvas(
            move |area, window, cx| {
                let has_focus = contents.read(cx).handle.contains_focused(window, cx);
                let had_focus = contents.update(cx, |all, _| {
                    std::mem::replace(&mut all.has_focus, has_focus)
                });
                if has_focus && !had_focus && window.last_input_was_keyboard() {
                    window.request_autoscroll(area);
                }
            },
            |_, _, _, _| {},
        );
        self.relative()
            .track_focus(&handle)
            .child(marker.absolute().inset_0())
    }
}

impl<T: InteractiveElement + ParentElement + Styled> RevealsFocus for T {}

fn shift(start: Pixels, end: Pixels, view_start: Pixels, view_end: Pixels) -> Pixels {
    let (first, last) = (view_start + px(MARGIN), view_end - px(MARGIN));
    if start < first || end - start > last - first {
        return first - start;
    }
    (last - end).min(px(0.))
}

fn offset_showing(
    target: Bounds<Pixels>,
    view: Bounds<Pixels>,
    offset: Point<Pixels>,
    max: Point<Pixels>,
) -> Point<Pixels> {
    let x = shift(target.left(), target.right(), view.left(), view.right());
    let y = shift(target.top(), target.bottom(), view.top(), view.bottom());
    point(
        (offset.x + x).clamp(-max.x, px(0.)),
        (offset.y + y).clamp(-max.y, px(0.)),
    )
}

pub fn follows_focus(scroll: &ScrollHandle) -> impl IntoElement + use<> {
    let scroll = scroll.clone();
    canvas(
        move |_, window, _| {
            let Some(target) = window.take_autoscroll() else {
                return;
            };
            let offset = scroll.offset();
            let next = offset_showing(target, scroll.bounds(), offset, scroll.max_offset());
            if next != offset {
                scroll.set_offset(next);
                window.request_animation_frame();
            }
            window.request_autoscroll(target + (next - offset));
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_0()
}

#[cfg(test)]
mod tests {
    use gpui::size;

    use super::*;

    #[test]
    fn a_focused_control_scrolls_into_view_and_no_further() {
        let area = |top: f32, height: f32| {
            Bounds::new(point(px(20.), px(top)), size(px(100.), px(height)))
        };
        let view = Bounds::new(point(px(-50.), px(0.)), size(px(400.), px(300.)));
        let max = point(px(0.), px(500.));
        let from = |offset: f32, target| {
            let next = offset_showing(target, view, point(px(0.), px(offset)), max);
            f32::from(next.y)
        };
        assert_eq!(from(-40., area(100., 40.)), -40.);
        assert_eq!(from(0., area(290., 40.)), -58.);
        assert_eq!(from(-200., area(-20., 40.)), -152.);
        assert_eq!(from(-10., area(-20., 40.)), 0.);
        assert_eq!(from(-490., area(600., 40.)), -500.);
    }
}

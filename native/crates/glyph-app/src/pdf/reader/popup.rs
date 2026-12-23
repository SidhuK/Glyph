use gpui::{BoxShadow, Context, IntoElement, ParentElement as _, Styled as _, div, point, px, rgb};

use super::{Reader, Tool};
use crate::theme::ring;

const WIDEST_SHARE: f32 = 0.45;
const FONT: f32 = 9.;

impl Reader {
    pub(super) fn render_popup(
        &self,
        page: usize,
        unit: f32,
        _: &Context<Self>,
    ) -> Option<impl IntoElement> {
        if self.tool != Tool::Select || self.press.is_some() {
            return None;
        }
        let note = self.notes.get(self.hovered.or(self.pinned)?)?;
        if note.page != page || note.comment.is_empty() {
            return None;
        }
        let (right, _) = self.bar_corner(note);
        let shape = &self.shapes[page];
        let [_, top, ..] = shape.rect_on_page(note.rect);
        let widest = shape.width * unit * WIDEST_SHARE;
        let left = (right * unit).min(shape.width * unit - widest).max(0.);
        Some(
            div()
                .absolute()
                .left(px(left))
                .top(px(top * unit))
                .max_w(px(widest))
                .p(px(6. * unit))
                .rounded(px(2. * unit))
                .bg(rgb(0xffff99))
                .text_color(gpui::black())
                .text_size(px(FONT * unit))
                .shadow(vec![
                    BoxShadow {
                        color: rgb(0x888888).into(),
                        offset: point(px(0.), px(2. * unit)),
                        blur_radius: px(2.5 * unit),
                        spread_radius: px(0.),
                        inset: false,
                    },
                    ring(1.5, rgb(0xffff4a).into()),
                ])
                .child(note.comment.clone()),
        )
    }
}

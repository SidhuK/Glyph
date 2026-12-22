use gpui::{Context, MouseMoveEvent, Pixels};

use super::{Table, layout::TableColumn};

pub struct Resizing {
    column: String,
    from: Pixels,
    grabbed: Pixels,
    limits: (Pixels, Pixels),
    width: Pixels,
}

impl Resizing {
    pub fn shown(&self) -> (&str, Pixels) {
        (&self.column, self.width)
    }

    pub fn is_for(&self, column: &str) -> bool {
        self.column == column
    }

    fn width_at(&self, position: Pixels) -> Pixels {
        let (least, most) = self.limits;
        (self.from + position - self.grabbed).clamp(least, most)
    }
}

impl Table {
    pub(super) fn start_resize(
        &mut self,
        column: &TableColumn,
        position: Pixels,
        cx: &mut Context<Self>,
    ) {
        let (least, most) = column.column.width_limits();
        self.resizing = Some(Resizing {
            column: column.column.id.clone(),
            from: column.width,
            grabbed: position,
            limits: (Pixels::from(least), Pixels::from(most)),
            width: column.width,
        });
        cx.notify();
    }

    pub(super) fn resize(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(resizing) = &mut self.resizing else {
            return;
        };
        let width = resizing.width_at(event.position.x);
        if resizing.width != width {
            resizing.width = width;
            self.arrange();
            cx.notify();
        }
    }

    pub(super) fn end_resize(&mut self, cx: &mut Context<Self>) {
        let Some(resizing) = self.resizing.take() else {
            return;
        };
        if resizing.width != resizing.from {
            let width = resizing.width.as_f32().round() as u32;
            self.collections.update(cx, |collections, cx| {
                collections.set_column_width(&resizing.column, width, cx);
            });
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use gpui::px;

    use super::*;

    #[test]
    fn a_drag_stays_inside_the_column_limits() {
        let resizing = Resizing {
            column: "tags".to_owned(),
            from: px(200.),
            grabbed: px(500.),
            limits: (px(64.), px(360.)),
            width: px(200.),
        };
        assert_eq!(resizing.width_at(px(540.)), px(240.));
        assert_eq!(resizing.width_at(px(0.)), px(64.));
        assert_eq!(resizing.width_at(px(2000.)), px(360.));
    }
}

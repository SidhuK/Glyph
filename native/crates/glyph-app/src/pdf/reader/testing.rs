use gpui::{
    App, Entity, FocusHandle, Focusable as _, Global, Pixels, Point, SharedString, WeakEntity,
    point, px,
};

use super::{Reader, Tool};

pub struct OpenReader(pub WeakEntity<Reader>);

impl Global for OpenReader {}

impl OpenReader {
    pub fn latest(cx: &App) -> Option<Entity<Reader>> {
        cx.try_global::<Self>()?.0.upgrade()
    }
}

impl Reader {
    pub fn is_ready(&self) -> bool {
        self.layout.is_some() && self.text(0).is_some()
    }

    pub fn is_locked(&self) -> bool {
        self.lock.is_some()
    }

    pub fn tool(&self) -> Tool {
        self.tool
    }

    pub fn save_error(&self) -> Option<&SharedString> {
        self.saving.error()
    }

    pub fn comment_focus(&self, cx: &App) -> Option<FocusHandle> {
        Some(self.comment.as_ref()?.input().focus_handle(cx))
    }

    pub fn position_of(&self, page: usize, [x, y]: [f32; 2]) -> Point<Pixels> {
        let Some(layout) = &self.layout else {
            return Point::default();
        };
        let (place, unit) = (layout.page(page, self.width()), layout.unit());
        let inside = point(px(place.left + x * unit), px(place.top + y * unit));
        self.scroll.bounds().origin + self.scroll.offset() + inside
    }
}

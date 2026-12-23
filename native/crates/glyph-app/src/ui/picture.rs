use gpui::{
    App, Hsla, IntoElement, Pixels, RenderOnce, SharedString, Size, Window, img, prelude::*, size,
    svg,
};

use crate::theme::ActiveTheme as _;

#[derive(IntoElement, Clone, Debug)]
pub struct Picture {
    path: SharedString,
    tint: Option<Hsla>,
    size: Option<Size<Pixels>>,
}

impl Picture {
    pub fn new(path: impl Into<SharedString>) -> Self {
        Self {
            path: path.into(),
            tint: None,
            size: None,
        }
    }

    pub fn tint(mut self, tint: Option<Hsla>) -> Self {
        self.tint = tint;
        self
    }

    pub fn square(self, side: Pixels) -> Self {
        self.sized(side, side)
    }

    pub fn sized(mut self, width: Pixels, height: Pixels) -> Self {
        self.size = Some(size(width, height));
        self
    }
}

impl RenderOnce for Picture {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let side = cx.theme().scale.icon.md;
        let area = self.size.unwrap_or(size(side, side));
        match self.tint {
            Some(tint) => svg()
                .path(self.path)
                .flex_none()
                .w(area.width)
                .h(area.height)
                .text_color(tint)
                .into_any_element(),
            None => img(self.path)
                .flex_none()
                .w(area.width)
                .h(area.height)
                .into_any_element(),
        }
    }
}

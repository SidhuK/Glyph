use gpui::{
    Animation, AnimationExt as _, AnyElement, App, Div, IntoElement, ParentElement, RenderOnce,
    StyleRefinement, Styled, Window, div, prelude::*,
};
use gpui_base::StyledExt as _;

use crate::theme::{ActiveTheme as _, motion};

#[derive(IntoElement, Default)]
pub struct FloatingSurface {
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl FloatingSurface {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Styled for FloatingSurface {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for FloatingSurface {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

pub fn surface(cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .bg(theme.colors.floating_surface_bg)
        .rounded(theme.radius.lg)
        .shadow(theme.floating_shadow())
        .text_color(theme.colors.text_primary)
        .text_size(theme.scale.text.sm)
}

impl RenderOnce for FloatingSurface {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        surface(cx)
            .occlude()
            .children(self.children)
            .refine_style(&self.style)
            .with_animation(
                "floating-surface",
                Animation::new(motion::FAST).with_easing(gpui::ease_out_quint()),
                |surface, progress| surface.opacity(progress),
            )
    }
}

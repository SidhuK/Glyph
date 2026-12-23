use gpui::{
    AnimationExt as _, AnyElement, App, Div, IntoElement, ParentElement, RenderOnce,
    StyleRefinement, Styled, Window, div, prelude::*,
};
use gpui_base::StyledExt as _;

use crate::theme::{
    ActiveTheme as _,
    motion::{Curve, MENU_IN},
};

#[derive(IntoElement, Default)]
pub struct FloatingSurface {
    style: StyleRefinement,
    children: Vec<AnyElement>,
    fades_in: bool,
}

impl FloatingSurface {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn fades_in(mut self) -> Self {
        self.fades_in = true;
        self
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
        let surface = surface(cx)
            .occlude()
            .children(self.children)
            .refine_style(&self.style);
        if !self.fades_in {
            return surface.into_any_element();
        }
        surface
            .with_animation(
                "floating-surface",
                Curve::EaseOut.animation(MENU_IN),
                |surface, progress| surface.opacity(progress),
            )
            .into_any_element()
    }
}

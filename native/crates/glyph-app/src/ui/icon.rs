use std::rc::Rc;

use gpui::{
    AnyElement, App, Hsla, IntoElement, Pixels, RenderOnce, SharedString, Styled as _,
    Transformation, Window, div, percentage, prelude::*, svg,
};

use crate::{assets::IconName, theme::ActiveTheme as _};

#[derive(IntoElement, Clone)]
pub struct Icon {
    name: IconName,
    size: Option<Pixels>,
    color: Option<Hsla>,
    stroke: Option<f32>,
    turn: f32,
}

impl Icon {
    pub fn new(name: IconName) -> Self {
        Self {
            name,
            size: None,
            color: None,
            stroke: None,
            turn: 0.,
        }
    }

    pub fn size(mut self, size: Pixels) -> Self {
        self.size = Some(size);
        self
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    pub fn stroke(mut self, width: f32) -> Self {
        self.stroke = Some(width);
        self
    }

    pub fn turn(mut self, turn: f32) -> Self {
        self.turn = turn;
        self
    }
}

impl RenderOnce for Icon {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let path = match self.stroke {
            Some(width) => self.name.path_with_stroke(width),
            None => self.name.path(),
        };
        svg()
            .path(path)
            .flex_none()
            .size(self.size.unwrap_or(cx.theme().scale.icon.md))
            .text_color(self.color.unwrap_or_else(|| window.text_style().color))
            .when(self.turn != 0., |icon| {
                icon.with_transformation(Transformation::rotate(percentage(self.turn)))
            })
    }
}

#[derive(IntoElement, Clone)]
pub enum Glyph {
    Icon(Icon),
    Emoji(SharedString),
    Drawn(Rc<dyn Fn(&App) -> AnyElement>),
}

impl From<IconName> for Glyph {
    fn from(name: IconName) -> Self {
        Self::Icon(Icon::new(name))
    }
}

impl From<Icon> for Glyph {
    fn from(icon: Icon) -> Self {
        Self::Icon(icon)
    }
}

impl Glyph {
    pub fn drawn<T: IntoElement>(draw: impl Fn(&App) -> T + 'static) -> Self {
        Self::Drawn(Rc::new(move |cx| draw(cx).into_any_element()))
    }

    pub fn size(self, size: Pixels) -> SizedGlyph {
        SizedGlyph { glyph: self, size }
    }
}

impl RenderOnce for Glyph {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let size = cx.theme().scale.icon.md;
        self.size(size)
    }
}

#[derive(IntoElement, Clone)]
pub struct SizedGlyph {
    glyph: Glyph,
    size: Pixels,
}

impl RenderOnce for SizedGlyph {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        match self.glyph {
            Glyph::Icon(icon) => icon.size(self.size).into_any_element(),
            Glyph::Emoji(emoji) => div()
                .flex()
                .flex_none()
                .size(self.size)
                .items_center()
                .justify_center()
                .text_size(self.size)
                .line_height(self.size)
                .child(emoji)
                .into_any_element(),
            Glyph::Drawn(draw) => div()
                .flex()
                .flex_none()
                .size(self.size)
                .items_center()
                .justify_center()
                .child(draw(cx))
                .into_any_element(),
        }
    }
}

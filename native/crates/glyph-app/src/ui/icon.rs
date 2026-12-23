use std::{fmt, sync::Arc};

use gpui::{
    AnyElement, App, FontWeight, Hsla, IntoElement, Pixels, RenderOnce, SharedString, Styled as _,
    Transformation, Window, div, percentage, prelude::*, size, svg,
};

use super::Picture;
use crate::{assets::IconName, theme::ActiveTheme as _};

const SWATCH_LETTER: &str = "A";

#[derive(IntoElement, Clone, Debug)]
pub struct Icon {
    name: IconName,
    size: Option<Pixels>,
    color: Option<Hsla>,
    stroke: Option<f32>,
    turn: f32,
    scale: f32,
}

impl Icon {
    pub fn new(name: IconName) -> Self {
        Self {
            name,
            size: None,
            color: None,
            stroke: None,
            turn: 0.,
            scale: 1.,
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

    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = scale;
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
            .when(self.turn != 0. || self.scale != 1., |icon| {
                let turn = percentage(self.turn.rem_euclid(1.));
                let scale = Transformation::scale(size(self.scale, self.scale));
                icon.with_transformation(scale.with_rotation(turn))
            })
    }
}

type Draw = dyn Fn(&App) -> AnyElement + Send + Sync;

#[derive(Clone)]
pub struct Drawing(Arc<Draw>);

impl fmt::Debug for Drawing {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Drawing")
    }
}

#[derive(IntoElement, Clone, Debug)]
pub enum Glyph {
    Icon(Icon),
    Emoji(SharedString),
    Drawn(Drawing),
    Picture(Picture),
    Letter {
        ink: Option<Hsla>,
        fill: Option<Hsla>,
    },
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

impl From<Picture> for Glyph {
    fn from(picture: Picture) -> Self {
        Self::Picture(picture)
    }
}

impl Glyph {
    pub fn drawn<T: IntoElement>(draw: impl Fn(&App) -> T + Send + Sync + 'static) -> Self {
        Self::Drawn(Drawing(Arc::new(move |cx| draw(cx).into_any_element())))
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

#[derive(IntoElement, Clone, Debug)]
pub struct SizedGlyph {
    glyph: Glyph,
    size: Pixels,
}

impl RenderOnce for SizedGlyph {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        match self.glyph {
            Glyph::Icon(icon) => icon.size(self.size).into_any_element(),
            Glyph::Picture(picture) => picture.square(self.size).into_any_element(),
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
            Glyph::Drawn(Drawing(draw)) => div()
                .flex()
                .flex_none()
                .size(self.size)
                .items_center()
                .justify_center()
                .child(draw(cx))
                .into_any_element(),
            Glyph::Letter { ink, fill } => {
                let theme = cx.theme();
                div()
                    .flex()
                    .flex_none()
                    .size(self.size)
                    .items_center()
                    .justify_center()
                    .rounded(theme.radius.sm)
                    .text_size(theme.scale.text.sm)
                    .line_height(self.size)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ink.unwrap_or(theme.colors.text_primary))
                    .when_some(fill, |letter, fill| letter.bg(fill))
                    .child(SWATCH_LETTER)
                    .into_any_element()
            }
        }
    }
}

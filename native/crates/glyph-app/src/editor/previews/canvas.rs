use std::sync::Arc;

use gpui::{
    AppContext as _, Bounds, Context, CursorStyle, EventEmitter, FocusHandle, Focusable,
    ImageSource, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Point, Render, RenderImage, ScrollDelta, ScrollEvent, SharedString, Size, Task, Window, canvas,
    div, img, point, prelude::*, px, size,
};

use super::{
    Drawing, PreviewKind,
    mermaid::{Palette, draw},
};
use crate::theme::{ActiveTheme as _, Theme, color::fade};

pub const MERMAID_HEIGHT: Pixels = px(480.);
pub const CANVAS_CONTEXT: &str = "PreviewCanvas";
const SMALLEST: f32 = 0.25;
const LARGEST: f32 = 4.;
const STEP: f32 = 1.2;
const INSET: f32 = 24.;
const PAN_STEP: f32 = 32.;
const SHARP_ENOUGH: f32 = 1.05;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    Canvas,
    Width,
}

pub enum CanvasEvent {
    Drawn,
    EditRequested,
}

enum Picture {
    Waiting,
    Ready(Arc<Drawing>),
    Failed(SharedString),
}

pub struct Canvas {
    kind: PreviewKind,
    source: SharedString,
    palette: Palette,
    picture: Picture,
    image: Option<(f32, Arc<RenderImage>)>,
    drawing: Option<Task<()>>,
    painting: Option<Task<()>>,
    zoom: f32,
    pan: Point<f32>,
    moved: bool,
    area: Size<f32>,
    origin: Point<Pixels>,
    dragged_from: Option<Point<Pixels>>,
    focus: FocusHandle,
}

impl EventEmitter<CanvasEvent> for Canvas {}

impl Focusable for Canvas {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Canvas {
    pub fn new(
        kind: PreviewKind,
        source: SharedString,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut canvas = Self {
            kind,
            source,
            palette: Palette::of(theme),
            picture: Picture::Waiting,
            image: None,
            drawing: None,
            painting: None,
            zoom: 1.,
            pan: point(0., 0.),
            moved: false,
            area: size(0., 0.),
            origin: Point::default(),
            dragged_from: None,
            focus: cx.focus_handle(),
        };
        canvas.draw(cx);
        canvas
    }

    pub fn follow(&mut self, theme: &Theme, cx: &mut Context<Self>) {
        let palette = Palette::of(theme);
        if palette != self.palette {
            self.palette = palette;
            self.draw(cx);
        }
    }

    fn ready(&self) -> Option<&Drawing> {
        match &self.picture {
            Picture::Ready(drawing) => Some(drawing),
            _ => None,
        }
    }

    fn natural(&self) -> Option<Size<f32>> {
        self.ready().map(Drawing::size)
    }

    pub fn height_in(&self, width: f32) -> Option<f32> {
        self.ready()
            .map(|drawing| drawing.size().height * drawing.zoom_in(width))
    }

    pub fn failed(&self) -> bool {
        matches!(self.picture, Picture::Failed(_))
    }

    fn fit_mode(&self) -> Fit {
        match self.kind {
            PreviewKind::Mermaid => Fit::Canvas,
            _ => Fit::Width,
        }
    }

    fn draw(&mut self, cx: &mut Context<Self>) {
        let (kind, source, palette) = (self.kind, self.source.clone(), self.palette.clone());
        let work = cx.background_spawn(async move {
            match kind {
                PreviewKind::Mermaid => draw(&source, &palette),
                _ => Drawing::read(source.trim(), palette.ink()),
            }
        });
        self.painting = None;
        self.drawing = Some(cx.spawn(async move |this, cx| {
            let drawn = work.await;
            this.update(cx, |canvas, cx| {
                canvas.image = None;
                canvas.picture = match drawn {
                    Ok(drawing) => Picture::Ready(Arc::new(drawing)),
                    Err(message) => Picture::Failed(message.into()),
                };
                canvas.fit();
                cx.emit(CanvasEvent::Drawn);
                cx.notify();
            })
            .ok();
        }));
    }

    fn fit(&mut self) {
        let (Some(drawing), true) = (self.ready(), self.area.width > 0.) else {
            return;
        };
        let natural = drawing.size();
        if self.fit_mode() == Fit::Width {
            self.zoom = drawing.zoom_in(self.area.width);
            self.pan = point(0., 0.);
            return;
        }
        let width = (self.area.width - INSET * 2.) / natural.width;
        let height = (self.area.height - INSET * 2.) / natural.height;
        self.zoom = width.min(height).clamp(SMALLEST, LARGEST);
        self.pan = point(
            (self.area.width - natural.width * self.zoom) / 2.,
            (self.area.height - natural.height * self.zoom) / 2.,
        );
        self.moved = false;
    }

    fn placed(&mut self, bounds: Bounds<Pixels>, cx: &mut Context<Self>) {
        self.origin = bounds.origin;
        let area = bounds.size.map(f32::from);
        if area == self.area {
            return;
        }
        let before = std::mem::replace(&mut self.area, area);
        if self.moved && before.width > 0. {
            self.pan.x += (area.width - before.width) / 2.;
            self.pan.y += (area.height - before.height) / 2.;
        } else {
            self.fit();
        }
        cx.notify();
    }

    fn zoom_at(&mut self, at: Point<f32>, factor: f32, cx: &mut Context<Self>) {
        let next = (self.zoom * factor).clamp(SMALLEST, LARGEST);
        if next == self.zoom {
            return;
        }
        let ratio = next / self.zoom;
        self.pan = point(
            at.x - (at.x - self.pan.x) * ratio,
            at.y - (at.y - self.pan.y) * ratio,
        );
        self.zoom = next;
        self.moved = true;
        cx.notify();
    }

    fn zoom_from_centre(&mut self, factor: f32, cx: &mut Context<Self>) {
        let centre = point(self.area.width / 2., self.area.height / 2.);
        self.zoom_at(centre, factor, cx);
    }

    fn pan_by(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        self.pan = point(self.pan.x + x, self.pan.y + y);
        self.moved = true;
        cx.notify();
    }

    fn sharpen(&mut self, screen: f32, cx: &mut Context<Self>) {
        let Picture::Ready(drawing) = &self.picture else {
            return;
        };
        let scale = self.zoom * screen;
        let sharp = |held: f32| scale / held < SHARP_ENOUGH && held / scale < 2.;
        if self.area.width <= 0.
            || self.painting.is_some()
            || self.image.as_ref().is_some_and(|(held, _)| sharp(*held))
        {
            return;
        }
        let drawing = drawing.clone();
        let work = cx.background_spawn(async move { drawing.paint(scale) });
        self.painting = Some(cx.spawn(async move |this, cx| {
            let painted = work.await;
            this.update(cx, |canvas, cx| {
                canvas.painting = None;
                match painted {
                    Ok(image) => canvas.image = Some((scale, image)),
                    Err(message) => canvas.picture = Picture::Failed(message.into()),
                }
                cx.notify();
            })
            .ok();
        }));
    }

    fn wheel(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !event.modifiers.platform && !event.modifiers.control {
            return;
        }
        cx.stop_propagation();
        let up = match event.delta {
            ScrollDelta::Pixels(delta) => delta.y > px(0.),
            ScrollDelta::Lines(delta) => delta.y > 0.,
        };
        let at = (event.position - self.origin).map(f32::from);
        self.zoom_at(at, if up { STEP } else { 1. / STEP }, cx);
    }

    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        if stroke.modifiers.platform || stroke.modifiers.control || stroke.modifiers.alt {
            return;
        }
        match stroke.key_char.as_deref().unwrap_or(&stroke.key) {
            "+" | "=" => self.zoom_from_centre(STEP, cx),
            "-" | "_" => self.zoom_from_centre(1. / STEP, cx),
            "0" => {
                self.fit();
                cx.notify();
            }
            _ => match stroke.key.as_str() {
                "up" => self.pan_by(0., PAN_STEP, cx),
                "down" => self.pan_by(0., -PAN_STEP, cx),
                "left" => self.pan_by(PAN_STEP, 0., cx),
                "right" => self.pan_by(-PAN_STEP, 0., cx),
                "enter" => cx.emit(CanvasEvent::EditRequested),
                _ => return,
            },
        }
        cx.stop_propagation();
    }

    fn press(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.prevent_default();
        window.focus(&self.focus, cx);
        self.dragged_from = Some(event.position);
        cx.notify();
    }

    fn drag(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(from) = self.dragged_from else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            self.dragged_from = None;
            cx.notify();
            return;
        }
        self.dragged_from = Some(event.position);
        let by = (event.position - from).map(f32::from);
        self.pan_by(by.x, by.y, cx);
    }

    fn listeners(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (measured, moved, released) = (cx.weak_entity(), cx.weak_entity(), cx.weak_entity());
        let dragging = self.dragged_from.is_some();
        canvas(
            move |bounds, window, _| {
                window.on_next_frame(move |_, cx| {
                    measured
                        .update(cx, |canvas, cx| canvas.placed(bounds, cx))
                        .ok();
                });
            },
            move |_, (), window, _| {
                if !dragging {
                    return;
                }
                window.on_mouse_event(move |event: &MouseMoveEvent, _, _, cx| {
                    moved.update(cx, |canvas, cx| canvas.drag(event, cx)).ok();
                });
                window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                    released
                        .update(cx, |canvas, cx| {
                            canvas.dragged_from = None;
                            cx.notify();
                        })
                        .ok();
                });
            },
        )
        .absolute()
        .inset_0()
    }

    fn error(&self, message: &SharedString, theme: &Theme) -> gpui::Div {
        let mono = self.kind == PreviewKind::Mermaid;
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p(px(24.))
            .text_size(theme.scale.text.sm)
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(theme.colors.status_danger_fg)
            .when(mono, |error| error.font_family(theme.fonts.mono.clone()))
            .child(message.clone())
    }
}

impl Render for Canvas {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sharpen(window.scale_factor(), cx);
        let theme = cx.theme().clone();
        let base = div()
            .id("preview-canvas")
            .relative()
            .size_full()
            .overflow_hidden()
            .child(self.listeners(cx));
        let natural = match &self.picture {
            Picture::Waiting => return base,
            Picture::Failed(message) => return base.child(self.error(message, &theme)),
            Picture::Ready(drawing) => drawing.size(),
        };
        let picture = self.image.clone().map(|(_, image)| {
            img(ImageSource::Render(image))
                .absolute()
                .left(px(self.pan.x))
                .top(px(self.pan.y))
                .w(px(natural.width * self.zoom))
                .h(px(natural.height * self.zoom))
        });
        if self.fit_mode() == Fit::Width {
            return base.children(picture);
        }
        let cursor = if self.dragged_from.is_some() {
            CursorStyle::ClosedHand
        } else {
            CursorStyle::OpenHand
        };
        let ring = fade(theme.colors.interactive_accent, 52.);
        base.track_focus(&self.focus)
            .key_context(CANVAS_CONTEXT)
            .cursor(cursor)
            .border_2()
            .border_color(gpui::transparent_black())
            .rounded(theme.radius.lg)
            .focus_visible(move |style| style.border_color(ring))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            .on_scroll(cx.listener(Self::wheel))
            .on_key_down(cx.listener(Self::key))
            .children(picture)
    }
}

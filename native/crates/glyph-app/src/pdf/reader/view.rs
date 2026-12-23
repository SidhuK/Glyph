use glyph_core::api::{NoteShape, PdfNote, STROKE_THICKNESS, TEXT_LEADING};
use gpui::{
    AnyElement, Bounds, Context, IntoElement, MouseButton, PathBuilder, Pixels, Point, Render,
    Rgba, Window, canvas, div, fill, img, point, prelude::*, px, relative, rgb, rgba, size,
};
use gpui_component::scroll::ScrollableElement as _;

use super::{
    Reader,
    editing::moved_area,
    keys::CONTEXT,
    marks::{note_color, quad_rect},
    pointer::{Press, track},
    text_note::FONT,
};
use crate::{pdf::notes::Held, theme::ActiveTheme as _, ui::measured};

pub const ACCENT: u32 = 0x0060df;
const SELECTED: u32 = 0x007aff80;
const WAITING_OPACITY: f32 = 0.5;

struct Marks {
    boxes: Vec<([f32; 4], Rgba)>,
    strokes: Vec<(Vec<[f32; 2]>, f32, Rgba)>,
    frames: Vec<[f32; 4]>,
}

fn paint_stroke(points: &[Point<Pixels>], width: f32, color: Rgba, window: &mut Window) {
    let Some((first, rest)) = points.split_first() else {
        return;
    };
    let mut path = PathBuilder::stroke(px(width));
    path.move_to(*first);
    for at in rest {
        path.line_to(*at);
    }
    match path.build() {
        Ok(path) => window.paint_path(path, color),
        Err(error) => tracing::debug!(%error, "a stroke has no shape"),
    }
}

impl Marks {
    fn paint(&self, bounds: Bounds<Pixels>, unit: f32, window: &mut Window) {
        let at = |x: f32, y: f32| bounds.origin + point(px(x * unit), px(y * unit));
        let area = |[left, top, right, bottom]: [f32; 4]| Bounds {
            origin: at(left, top),
            size: size(px((right - left) * unit), px((bottom - top) * unit)),
        };
        for (rect, color) in &self.boxes {
            window.paint_quad(fill(area(*rect), *color));
        }
        for (points, width, color) in &self.strokes {
            let points: Vec<_> = points.iter().map(|[x, y]| at(*x, *y)).collect();
            paint_stroke(&points, width * unit, *color, window);
        }
        for frame in &self.frames {
            let frame = area(*frame).dilate(px(2. * unit));
            window.paint_quad(gpui::outline(frame, rgb(ACCENT), gpui::BorderStyle::Solid));
        }
    }
}

impl Reader {
    pub(super) fn bar_corner(&self, note: &PdfNote) -> (f32, f32) {
        let rect = match &note.shape {
            NoteShape::Highlight(quads) => quads.last().map_or(note.rect, quad_rect),
            _ => note.rect,
        };
        let [_, _, right, bottom] = self.shapes[note.page].rect_on_page(rect);
        (right, bottom)
    }

    fn marks(&self, page: usize) -> Marks {
        let shape = self.shapes[page];
        let mut marks = Marks {
            boxes: Vec::new(),
            strokes: Vec::new(),
            frames: Vec::new(),
        };
        if let Some((from, to)) = self.selection.and_then(|selection| selection.on(page))
            && let Some(text) = self.text(page)
        {
            let color = rgba(SELECTED);
            let boxes = text.boxes(from, to).into_iter();
            marks.boxes.extend(boxes.map(|area| (area, color)));
        }
        if !self.is_fresh(page) {
            for held in self.notes.on_page(page) {
                self.waiting_mark(held, &mut marks);
            }
        }
        let faded = |color: Rgba| Rgba {
            a: WAITING_OPACITY,
            ..color
        };
        match &self.press {
            Some(Press::Stroke { page: on, points }) if *on == page => {
                let [red, green, blue] = glyph_core::api::HIGHLIGHT_COLORS[0];
                let color = gpui::rgb(u32::from_be_bytes([0, red, green, blue]));
                marks
                    .strokes
                    .push((points.clone(), STROKE_THICKNESS, faded(color)));
            }
            _ => {}
        }
        if let Some((id, note)) = self.selected_note()
            && note.page == page
            && self.is_text_note(id)
        {
            let area = shape.rect_on_page(note.rect);
            marks.frames.push(match &self.press {
                Some(Press::Text { by, .. }) => moved_area(&shape, area, *by),
                _ => area,
            });
        }
        marks
    }

    fn waiting_mark(&self, held: &Held, marks: &mut Marks) {
        if held.note.source.is_some() && !self.notes.is_changed(held) {
            return;
        }
        let shape = &self.shapes[held.note.page];
        let color = Rgba {
            a: WAITING_OPACITY,
            ..note_color(&held.note)
        };
        match &held.note.shape {
            NoteShape::Highlight(quads) => marks.boxes.extend(
                quads
                    .iter()
                    .map(|quad| (shape.rect_on_page(quad_rect(quad)), color)),
            ),
            NoteShape::Stroke { points, thickness } => {
                let points = points.iter().map(|point| shape.to_page(*point)).collect();
                marks.strokes.push((points, *thickness, color));
            }
            NoteShape::Text { .. } => {}
        }
    }

    fn overlay_texts(&self, page: usize, unit: f32) -> Vec<AnyElement> {
        let is_shown = |held: &&Held| {
            let is_waiting = !self.is_fresh(page) && self.notes.is_changed(held);
            (!held.note.is_drawn || is_waiting) && !self.is_writing(held.id)
        };
        self.notes
            .on_page(page)
            .filter(is_shown)
            .filter_map(|held| {
                let NoteShape::Text { text, size } = &held.note.shape else {
                    return None;
                };
                let [left, top, ..] = self.shapes[page].rect_on_page(held.note.rect);
                Some(
                    div()
                        .absolute()
                        .left(px(left * unit))
                        .top(px(top * unit))
                        .font_family(FONT)
                        .text_size(px(size * unit))
                        .line_height(relative(TEXT_LEADING))
                        .text_color(note_color(&held.note))
                        .whitespace_nowrap()
                        .child(text.clone())
                        .into_any_element(),
                )
            })
            .collect()
    }

    fn render_page(&self, page: usize, cx: &Context<Self>) -> Option<AnyElement> {
        let layout = self.layout.as_ref()?;
        let (place, unit) = (layout.page(page, self.width()), layout.unit());
        let marks = self.marks(page);
        let picture = self.pictures.get(&page).map(|picture| &picture.drawn);
        Some(
            div()
                .absolute()
                .left(px(place.left))
                .top(px(place.top))
                .w(px(place.width))
                .h(px(place.height))
                .bg(gpui::white())
                .map(|sheet| match picture {
                    Some(Ok(image)) => sheet.child(img(image.clone()).absolute().size_full()),
                    Some(Err(error)) => sheet.child(
                        div()
                            .p(px(24.))
                            .text_color(cx.theme().colors.text_error)
                            .child(error.clone()),
                    ),
                    None => sheet,
                })
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, (), window, _| marks.paint(bounds, unit, window),
                    )
                    .absolute()
                    .size_full(),
                )
                .children(self.overlay_texts(page, unit))
                .children(self.render_popup(page, unit, cx))
                .children(self.render_draft(page, unit, cx))
                .children(self.render_selection_button(page, unit, cx))
                .children(self.render_note_bar(page, unit, cx))
                .into_any_element(),
        )
    }

    fn render_stage(&self, cx: &Context<Self>) -> impl IntoElement {
        let height = self.layout.as_ref().map_or(0., |layout| layout.height());
        let width = self
            .layout
            .as_ref()
            .map_or(0., |layout| layout.width(self.width()));
        let pages: Vec<AnyElement> = self
            .visible()
            .filter_map(|page| self.render_page(page, cx))
            .collect();
        let reader = cx.entity();
        div()
            .id("pdf-pages")
            .size_full()
            .overflow_scroll()
            .track_scroll(&self.scroll)
            .cursor(self.cursor())
            .on_mouse_down(MouseButton::Left, cx.listener(Self::pressed))
            .child(
                div()
                    .relative()
                    .w(px(width))
                    .h(px(height))
                    .children(pages)
                    .child(
                        canvas(|_, _, _| {}, move |_, (), window, _| track(&reader, window))
                            .absolute()
                            .size_0(),
                    ),
            )
    }
}

impl Render for Reader {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.refresh(window, cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().colors.bg_canvas)
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_action(cx.listener(Self::on_copy))
            .on_action(cx.listener(Self::on_select_all))
            .on_action(cx.listener(Self::on_undo))
            .on_action(cx.listener(Self::on_redo))
            .child(self.render_toolbar(cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(measured(
                        self.viewport,
                        |reader: &mut Self, size| reader.sized(size),
                        cx,
                    ))
                    .child(self.render_stage(cx))
                    .vertical_scrollbar(&self.scroll)
                    .horizontal_scrollbar(&self.scroll)
                    .children(self.render_comment(cx)),
            )
    }
}

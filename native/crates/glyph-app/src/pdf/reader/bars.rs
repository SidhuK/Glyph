use glyph_core::api::{HIGHLIGHT_COLORS, highlight_color};
use gpui::{
    BoxShadow, Context, Div, ElementId, Hsla, IntoElement, ParentElement as _, Styled as _, div,
    point, prelude::*, px, rgb, rgba,
};

use super::{Reader, Tool, marks::note_color};
use crate::{
    assets::IconName,
    t,
    theme::ActiveTheme as _,
    ui::{FocusRing as _, Hinted as _, Icon},
};

const HEIGHT: f32 = 34.;
const BELOW: f32 = 6.;

struct BarColors {
    fill: Hsla,
    ink: Hsla,
    border: Hsla,
    hover: Hsla,
    swatch: Hsla,
    chosen: Hsla,
}

fn bar_colors(is_dark: bool) -> BarColors {
    let pick = |light: u32, dark: u32| rgb(if is_dark { dark } else { light }).into();
    BarColors {
        fill: pick(0xf0f0f4, 0x2b2a33),
        ink: pick(0x2e2e56, 0xfbfbfe),
        border: pick(0x8f8f9d, 0x8f8f9d),
        hover: pick(0xe0e0e6, 0x52525e),
        swatch: pick(0xcfcfd8, 0x52525e),
        chosen: pick(0x0060df, 0xaaf2ff),
    }
}

fn frame(colors: &BarColors) -> Div {
    div()
        .occlude()
        .bg(colors.fill)
        .border_1()
        .border_color(colors.border)
        .rounded(px(6.))
        .shadow(vec![BoxShadow {
            color: rgba(0x3a394433).into(),
            offset: point(px(0.), px(2.)),
            blur_radius: px(3.),
            spread_radius: px(0.),
            inset: false,
        }])
}

impl Reader {
    fn button(&self, id: impl Into<ElementId>, colors: &BarColors) -> gpui::Stateful<Div> {
        let hover = colors.hover;
        div()
            .id(id)
            .flex()
            .h(px(28.))
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(move |button| button.bg(hover).rounded(px(2.)))
    }

    pub(super) fn render_note_bar(
        &self,
        page: usize,
        unit: f32,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement> {
        let (id, note) = self.selected_note()?;
        if note.page != page || !self.can_edit() || self.draft.is_some() {
            return None;
        }
        let colors = bar_colors(cx.theme().is_dark());
        let (right, bottom) = self.bar_corner(&note);
        let icon = |name, size: f32| Icon::new(name).size(px(size)).color(colors.ink);
        let is_text = self.is_text_note(id);
        let color = (!is_text).then(|| {
            self.button("pdf-note-color", &colors)
                .relative()
                .gap(px(4.))
                .p(px(4.))
                .when(self.picking_color, |button| button.bg(colors.hover))
                .child(
                    div()
                        .size(px(16.))
                        .rounded_full()
                        .border_1()
                        .border_color(colors.swatch)
                        .bg(note_color(&note)),
                )
                .child(
                    icon(IconName::ArrowDown01Icon, 12.).turn(if self.picking_color {
                        0.5
                    } else {
                        0.
                    }),
                )
                .on_click(cx.listener(|reader, _, _, cx| {
                    reader.picking_color = !reader.picking_color;
                    cx.notify();
                }))
                .when(self.picking_color, |button| {
                    button.child(self.render_colors(note.color, &colors, cx))
                })
        });
        let divider = || {
            div()
                .w(px(1.))
                .h(px(HEIGHT - 2.))
                .mx(px(2.))
                .bg(colors.border)
        };
        Some(
            div()
                .absolute()
                .left(px(right * unit))
                .top(px(bottom * unit + BELOW))
                .w(px(0.))
                .flex()
                .justify_end()
                .child(
                    frame(&colors)
                        .flex()
                        .flex_none()
                        .items_center()
                        .h(px(HEIGHT))
                        .px(px(2.))
                        .children(color)
                        .when(!is_text, |bar| bar.child(divider()))
                        .child(
                            self.button("pdf-note-delete", &colors)
                                .w(px(28.))
                                .child(icon(IconName::Delete02Icon, 16.))
                                .on_click(cx.listener(|reader, _, window, cx| {
                                    reader.delete_selected(window, cx);
                                })),
                        ),
                ),
        )
    }

    fn render_colors(
        &self,
        current: [f32; 3],
        colors: &BarColors,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        frame(colors)
            .absolute()
            .top(px(32.))
            .left(px(-2.))
            .right(px(-2.))
            .py(px(8.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(11.))
            .children(HIGHLIGHT_COLORS.map(|color| {
                let [red, green, blue] = highlight_color(color);
                let is_chosen = current == highlight_color(color);
                let fill = gpui::Rgba {
                    r: red,
                    g: green,
                    b: blue,
                    a: 1.,
                };
                let chosen = colors.chosen;
                div()
                    .id(ElementId::Name(format!("pdf-color-{color:?}").into()))
                    .size(px(24.))
                    .m(px(-4.))
                    .p(px(2.))
                    .rounded_full()
                    .cursor_pointer()
                    .tab_index(0)
                    .inner_focus_ring(cx)
                    .border_2()
                    .border_color(gpui::transparent_black())
                    .when(is_chosen, |swatch| swatch.border_color(chosen))
                    .hover(move |swatch| swatch.border_color(chosen))
                    .child(
                        div()
                            .size_full()
                            .rounded_full()
                            .border_1()
                            .border_color(colors.swatch)
                            .bg(fill),
                    )
                    .on_click(cx.listener(move |reader, _, _, cx| {
                        cx.stop_propagation();
                        reader.picking_color = false;
                        reader.recolor(color, cx);
                    }))
            }))
    }

    pub(super) fn render_selection_button(
        &self,
        page: usize,
        unit: f32,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement> {
        let is_offered = self.tool == Tool::Select && self.press.is_none() && self.can_edit();
        let selection = self.selection.filter(|_| is_offered)?;
        if selection.is_empty() || selection.ends().1.page != page {
            return None;
        }
        let (from, to) = selection.on(page)?;
        let [_, _, right, bottom] = *self.text(page)?.boxes(from, to).last()?;
        let colors = bar_colors(cx.theme().is_dark());
        Some(
            frame(&colors)
                .absolute()
                .left(px(right * unit - HEIGHT))
                .top(px(bottom * unit + BELOW))
                .size(px(HEIGHT))
                .p(px(2.))
                .child(
                    self.button("pdf-highlight-selection", &colors)
                        .size(px(28.))
                        .child(
                            Icon::new(IconName::HighlighterIcon)
                                .size(px(16.))
                                .color(colors.ink),
                        )
                        .relative()
                        .hinted(t!("pdf.toolHighlight"))
                        .on_click(cx.listener(|reader, _, window, cx| {
                            reader.highlight_selection(window, cx);
                        })),
                ),
        )
    }
}

use glyph_core::{
    activity::DaySpan,
    dates::localized::{DateStyle, format_localized},
};
use gpui::{
    Context, FontWeight, Hsla, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, Role, Window, div, prelude::*, px,
};

use super::{
    cells::paint_cells,
    sizes::{DAYS, MONTHS, Sizes},
    tray::{Drag, Unfolding, YearTray},
    year_data::Year,
};
use crate::{
    assets::IconName,
    i18n::app_language,
    theme::ActiveTheme as _,
    ui::{FocusRing as _, Icon, text_width},
};

const LABEL_WEEKS: usize = 2;
const MONTH_LEADING: f32 = 13.;
const MONTH_GAP: Pixels = px(4.);
const RING_ROOM: f32 = 4.;
const EDGE: f32 = 5.;

impl YearTray {
    fn date_at(&self, position: Point<Pixels>, sizes: Sizes) -> Option<chrono::NaiveDate> {
        let (column, row) = sizes.cell_at(position - self.grid_origin.get())?;
        Some(self.year.as_ref()?.cell(column, row)?.date)
    }

    fn drag_ended(&mut self, date: Option<chrono::NaiveDate>, cx: &mut Context<Self>) {
        if let Some(drag) = self.drag.take() {
            self.choose(DaySpan::between(drag.from, date.unwrap_or(drag.to)), cx);
            cx.notify();
        }
    }

    fn pointed(&mut self, event: &MouseMoveEvent, sizes: Sizes, cx: &mut Context<Self>) {
        let date = self.date_at(event.position, sizes);
        if self.drag.is_some() && event.pressed_button != Some(MouseButton::Left) {
            self.drag = None;
            cx.notify();
        }
        if let (Some(drag), Some(date)) = (&mut self.drag, date)
            && drag.to != date
        {
            drag.to = date;
            cx.notify();
        }
        if date.is_some() && date != self.hovered {
            self.hovered = date;
            cx.notify();
        }
    }

    fn render_months(
        &self,
        year: &Year,
        sizes: Sizes,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        let text_size = theme.scale.text.xs2;
        let last = year.heatmap.weeks.len().saturating_sub(LABEL_WEEKS);
        let labels = year.heatmap.weeks.iter().enumerate();
        let mut free_from = px(0.);
        let labels = labels.filter_map(|(column, week)| {
            let start = week.month_start.filter(|_| column <= last)?;
            let name = format_localized(start, app_language(), DateStyle::ShortMonth);
            let left = px(sizes.left + column as f32 * sizes.pitch);
            let right = left + text_width(&name, text_size, FontWeight::SEMIBOLD, window, cx);
            if left < free_from || right > self.width {
                return None;
            }
            free_from = right + MONTH_GAP;
            let is_on = self.span.is_some_and(|span| span.contains(start));
            let label = div()
                .id(("year-month", column))
                .absolute()
                .top_0()
                .left(left)
                .text_size(text_size)
                .line_height(px(MONTH_LEADING))
                .whitespace_nowrap()
                .text_color(if is_on {
                    colors.text_primary
                } else {
                    colors.text_tertiary
                })
                .font_weight(if is_on {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .aria_label(name.clone())
                .child(name);
            Some(match self.is_open() {
                true => label
                    .debug_selector(move || format!("year-month:{start}"))
                    .cursor_pointer()
                    .role(Role::Button)
                    .tab_index(0)
                    .inner_focus_ring(cx)
                    .hover(move |style| style.text_color(colors.text_primary))
                    .on_click(cx.listener(move |tray, _, _, cx| {
                        tray.choose(DaySpan::month_of(start), cx);
                    })),
                false => label.group_hover("year-tray", move |style| {
                    style.text_color(colors.text_primary)
                }),
            })
        });
        div()
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(px(MONTHS))
            .children(labels.collect::<Vec<_>>())
    }

    fn render_weekdays(
        &self,
        year: &Year,
        sizes: Sizes,
        shown: f32,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let labels = year.labeled_rows().map(|(row, date)| {
            div()
                .absolute()
                .left_0()
                .top(px(MONTHS + row as f32 * sizes.pitch))
                .text_size(theme.scale.text.xs2)
                .line_height(px(sizes.cell))
                .font_weight(FontWeight::NORMAL)
                .text_color(theme.colors.text_secondary)
                .child(format_localized(
                    date,
                    app_language(),
                    DateStyle::ShortWeekday,
                ))
        });
        div().opacity(shown).children(labels)
    }

    fn render_mark(&self, shown: f32, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        div()
            .absolute()
            .left_0()
            .top_0()
            .h_full()
            .flex()
            .items_center()
            .opacity(1. - shown)
            .text_color(colors.text_tertiary)
            .group_hover("year-tray", move |style| {
                style.text_color(colors.text_primary)
            })
            .child(Icon::new(IconName::Calendar03Icon).size(theme.scale.icon.lg))
    }

    pub(super) fn render_body(
        &self,
        year: &std::rc::Rc<Year>,
        sizes: Sizes,
        colors: [Hsla; 5],
        unfolding: Unfolding,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let width = sizes.pitch * year.heatmap.weeks.len() as f32;
        let cells = div()
            .id("year-days")
            .debug_selector(|| "year-days".into())
            .absolute()
            .top(px(MONTHS - RING_ROOM))
            .left(px(sizes.left - RING_ROOM))
            .w(px(width + RING_ROOM * 2.))
            .h(px(sizes.pitch * DAYS as f32 + RING_ROOM * 2.))
            .p(px(RING_ROOM))
            .child(paint_cells(self, year, sizes, colors, unfolding, cx));
        let cells = match self.is_open() {
            false => cells,
            true => cells
                .track_focus(&self.grid_focus.clone().tab_stop(true))
                .on_key_down(cx.listener(Self::pressed_in_grid))
                .cursor_pointer()
                .on_hover(cx.listener(|tray, is_over: &bool, _, cx| {
                    if !is_over {
                        tray.hovered = None;
                        cx.notify();
                    }
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |tray, event: &MouseDownEvent, window, cx| {
                        let Some(date) = tray.date_at(event.position, sizes) else {
                            return;
                        };
                        tray.drag = Some(Drag {
                            from: date,
                            to: date,
                        });
                        tray.focused = Some(date);
                        window.focus(&tray.grid_focus, cx);
                        cx.notify();
                    }),
                )
                .on_mouse_move(cx.listener(move |tray, event, _, cx| {
                    tray.pointed(event, sizes, cx);
                }))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(move |tray, event: &MouseUpEvent, _, cx| {
                        tray.drag_ended(tray.date_at(event.position, sizes), cx);
                    }),
                )
                .on_mouse_up_out(
                    MouseButton::Left,
                    cx.listener(|tray, _, _, cx| tray.drag_ended(None, cx)),
                ),
        };
        let body = div()
            .relative()
            .h(px(sizes.body_height(unfolding.height)))
            .child(self.render_mark(unfolding.shown, cx))
            .child(self.render_months(year, sizes, window, cx))
            .child(self.render_weekdays(year, sizes, unfolding.shown, cx))
            .child(cells);
        div()
            .mx(px(-EDGE))
            .px(px(EDGE))
            .overflow_x_hidden()
            .child(body)
    }
}

use std::ops::Range;

use gpui::{
    AnyElement, Background, Context, Hsla, IntoElement, MouseButton, MouseMoveEvent, Render,
    Window, canvas, div, linear_color_stop, linear_gradient, prelude::*, px, uniform_list,
};
use gpui_component::scroll::ScrollableElement as _;

use super::{Table, drag::DraggedRow, items::TableItem, layout::TableColumn, row::ROW};
use crate::{t, theme::ActiveTheme as _};

const TRAILING_FADE: f32 = 40.;

#[derive(Clone, Copy, Debug)]
pub struct Surface {
    pub rest: Hsla,
    pub hover: Hsla,
}

impl Surface {
    pub fn still(color: Hsla) -> Self {
        Self {
            rest: color,
            hover: color,
        }
    }
}

fn trailing_fade(surface: Hsla) -> Background {
    linear_gradient(
        90.,
        linear_color_stop(surface.opacity(0.), 0.),
        linear_color_stop(surface, 1.),
    )
}

impl Table {
    pub(super) fn render_cells(
        &self,
        surface: Surface,
        cx: &mut Context<Self>,
        mut render: impl FnMut(&Self, &TableColumn, &mut Context<Self>) -> AnyElement,
    ) -> Vec<AnyElement> {
        let layout = &self.layout;
        let (overflow, scrolled) = (self.overflow(), self.scrolled());
        let pinned = layout.pinned_count();
        if overflow <= px(0.) {
            return layout
                .columns
                .iter()
                .map(|column| render(self, column, cx))
                .collect();
        }
        let visible = layout.visible(scrolled, self.width);
        let space = |range: Range<usize>| {
            div()
                .flex_none()
                .w(layout.width_of(range))
                .into_any_element()
        };
        let mut cells = vec![space(0..visible.start)];
        for column in &layout.columns[visible] {
            cells.push(render(self, column, cx));
        }
        let held = layout.columns[..pinned].iter();
        let held: Vec<_> = held.map(|column| render(self, column, cx)).collect();
        cells.push(
            div()
                .absolute()
                .flex()
                .top_0()
                .left(scrolled)
                .h_full()
                .bg(surface.rest)
                .group_hover(ROW, move |style| style.bg(surface.hover))
                .children(held)
                .into_any_element(),
        );
        if scrolled + px(1.) < overflow {
            cells.push(
                div()
                    .absolute()
                    .top_0()
                    .left(scrolled + self.width - px(TRAILING_FADE))
                    .w(px(TRAILING_FADE))
                    .h_full()
                    .bg(trailing_fade(surface.rest))
                    .group_hover(ROW, move |style| style.bg(trailing_fade(surface.hover)))
                    .into_any_element(),
            );
        }
        cells
    }

    fn render_rows(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        self.load_near(range.end, cx);
        let Some(shown) = &self.shown else {
            return Vec::new();
        };
        let items = shown.items.clone();
        items.items[range]
            .iter()
            .map(|item| match item {
                TableItem::Group(group) => self.render_group(group, cx),
                TableItem::Row { row, group } => self.render_row(row, group.as_ref(), window, cx),
            })
            .collect()
    }

    fn render_empty(&self, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        div()
            .py(px(28.))
            .px(px(16.))
            .text_center()
            .text_size(theme.scale.text.sm)
            .text_color(theme.colors.text_tertiary)
            .child(t!("collections.table.empty"))
            .into_any_element()
    }
}

impl Render for Table {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.sync(cx) {
            return div().into_any_element();
        }
        let count = self
            .shown
            .as_ref()
            .map_or(0, |shown| shown.items.items.len());
        let body = match count {
            0 => self.render_empty(cx),
            _ => {
                let mut rows = uniform_list("table-rows", count, cx.processor(Self::render_rows))
                    .flex_1()
                    .min_h_0()
                    .track_scroll(&self.rows);
                rows.style().restrict_scroll_to_axis = Some(true);
                rows.into_any_element()
            }
        };
        let table = cx.entity().downgrade();
        let known = self.width;
        let measure = canvas(
            move |bounds, window, cx| {
                let width = bounds.size.width;
                if width == known {
                    return;
                }
                let table = table.clone();
                window.defer(cx, move |_, cx| {
                    if let Some(table) = table.upgrade() {
                        table.update(cx, |table, cx| {
                            table.width = width;
                            cx.notify();
                        });
                    }
                });
            },
            |_, _, _, _| {},
        );
        let is_resizing = self.resizing.is_some();
        div()
            .id("database-table")
            .relative()
            .flex_1()
            .min_h_0()
            .bg(cx.theme().colors.bg_primary)
            .on_drag_move::<DraggedRow>(cx.listener(Self::drag_over))
            .when(is_resizing, |shell| {
                shell
                    .cursor_col_resize()
                    .on_mouse_move(
                        cx.listener(|table, event: &MouseMoveEvent, _, cx| table.resize(event, cx)),
                    )
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|table, _, _, cx| table.end_resize(cx)),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|table, _, _, cx| table.end_resize(cx)),
                    )
            })
            .child(measure.absolute().inset_0())
            .child(
                div()
                    .id("table-columns")
                    .size_full()
                    .overflow_x_scroll()
                    .restrict_scroll_to_axis()
                    .track_scroll(&self.scroll)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .h_full()
                            .min_w_full()
                            .when(self.overflow() > px(0.), |content| {
                                content.w(self.layout.min_width())
                            })
                            .child(self.render_header(cx))
                            .child(body),
                    ),
            )
            .vertical_scrollbar(&self.rows)
            .horizontal_scrollbar(&self.scroll)
            .into_any_element()
    }
}

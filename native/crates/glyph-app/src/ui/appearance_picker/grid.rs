use std::rc::Rc;

use gpui::{
    Context, FontWeight, IntoElement, Pixels, ScrollStrategy, Size, div, prelude::*, px, size,
};
use gpui_base::v_virtual_list;

use super::{AppearancePicker, appearance_glyph, groups::PickerOption};
use crate::{
    t,
    theme::{ActiveTheme as _, TextColor, ring},
    ui::{Hinted as _, HoverFill, HoverFilled as _},
};

const COLUMNS: usize = 8;
const GAP: f32 = 2.;
const CELL: f32 = 34.25;
const LABEL_HEIGHT: f32 = 30.;
const SWATCH: f32 = 16.;

#[derive(Clone)]
enum GridRow {
    Label(gpui::SharedString),
    Options(usize, Vec<PickerOption>),
}

impl GridRow {
    fn height(&self) -> Pixels {
        match self {
            Self::Label(_) => px(LABEL_HEIGHT),
            Self::Options(..) => px(CELL + GAP),
        }
    }
}

impl AppearancePicker {
    fn rows(&self) -> Vec<GridRow> {
        let mut first = 0;
        self.groups
            .iter()
            .flat_map(|group| {
                let label = group.label.clone().map(GridRow::Label);
                let options = group
                    .options
                    .chunks(COLUMNS)
                    .enumerate()
                    .map(|(row, chunk)| GridRow::Options(first + row * COLUMNS, chunk.to_vec()));
                let rows: Vec<_> = label.into_iter().chain(options).collect();
                first += group.options.len();
                rows
            })
            .collect()
    }

    fn option_at(&self, index: usize) -> Option<&PickerOption> {
        self.groups
            .iter()
            .flat_map(|group| &group.options)
            .nth(index)
    }

    pub(super) fn navigate(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let count: usize = self.groups.iter().map(|group| group.options.len()).sum();
        let next = match (key, self.highlighted) {
            ("enter", highlighted) => {
                let searching = !self.query.read(cx).value().is_empty();
                let index = highlighted.or(searching.then_some(0));
                let option = index.and_then(|index| self.option_at(index)).cloned();
                if let Some(option) = option {
                    self.select(option.id, cx);
                }
                return true;
            }
            ("down", None) => 0,
            ("down", Some(index)) => index + COLUMNS,
            ("up", Some(index)) if index < COLUMNS => {
                self.highlighted = None;
                cx.notify();
                return true;
            }
            ("up", Some(index)) => index - COLUMNS,
            ("left", Some(index)) => index.saturating_sub(1),
            ("right", Some(index)) => index + 1,
            _ => return false,
        };
        if count == 0 {
            return false;
        }
        let next = next.min(count - 1);
        self.highlighted = Some(next);
        let row = self.rows().iter().position(|row| {
            matches!(row, GridRow::Options(first, options) if (*first..first + options.len()).contains(&next))
        });
        if let Some(row) = row {
            self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
        }
        cx.notify();
        true
    }

    pub(super) fn render_grid(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let rows = Rc::new(self.rows());
        if self.option_at(0).is_none() {
            let theme = cx.theme();
            return div()
                .flex_1()
                .px(px(8.))
                .py(px(32.))
                .text_center()
                .text_color(theme.colors.text_tertiary)
                .child(t!("appearancePicker.noResults"))
                .into_any_element();
        }
        let sizes: Vec<Size<Pixels>> = rows.iter().map(|row| size(px(0.), row.height())).collect();
        let list = v_virtual_list(
            cx.entity(),
            "appearance-options",
            Rc::new(sizes),
            move |picker, visible, _, cx| {
                visible
                    .map(|index| picker.render_row(&rows[index], cx).into_any_element())
                    .collect()
            },
        )
        .track_scroll(&self.scroll);
        div()
            .flex_1()
            .min_h_0()
            .px(px(8.))
            .text_color(cx.theme().colors.text_secondary)
            .child(list)
            .into_any_element()
    }

    fn render_row(&self, row: &GridRow, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        match row {
            GridRow::Label(label) => {
                let theme = cx.theme();
                div()
                    .h(px(LABEL_HEIGHT))
                    .w_full()
                    .pt(px(8.))
                    .px(px(4.))
                    .text_size(theme.scale.text.xs)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.colors.text_tertiary)
                    .child(label.clone())
            }
            GridRow::Options(first, options) => {
                let cells: Vec<_> = options
                    .iter()
                    .enumerate()
                    .map(|(column, option)| {
                        self.render_option(first + column, option, cx)
                            .into_any_element()
                    })
                    .collect();
                div()
                    .flex()
                    .w_full()
                    .gap(px(GAP))
                    .pb(px(GAP))
                    .children(cells)
            }
        }
    }

    fn render_option(
        &self,
        index: usize,
        option: &PickerOption,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        let selected = self.icon.as_ref() == Some(&option.id);
        let tint = self
            .color
            .filter(|_| selected)
            .map(|color| color.resolve(theme));
        let highlighted = self.highlighted == Some(index);
        let id = option.id.clone();
        div()
            .id(("option", index))
            .flex()
            .flex_none()
            .size(px(CELL))
            .items_center()
            .justify_center()
            .rounded(theme.radius.md)
            .when(highlighted, |cell| cell.bg(colors.bg_hover))
            .when(selected, |cell| {
                cell.bg(colors.bg_active).text_color(colors.text_primary)
            })
            .when_some(tint, |cell, tint| cell.text_color(tint))
            .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
            .children(appearance_glyph(&option.id).map(|glyph| glyph.size(theme.scale.icon.lg)))
            .on_click(cx.listener(move |picker, _, _, cx| picker.select(id.clone(), cx)))
            .hinted(option.label.clone())
    }

    pub(super) fn render_colors(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let choices = std::iter::once(None).chain(TextColor::ALL.map(Some));
        let swatches: Vec<_> = choices
            .enumerate()
            .map(|(index, color)| self.render_swatch(index, color, cx).into_any_element())
            .collect();
        let theme = cx.theme();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(7.))
            .px(px(12.))
            .py(px(9.))
            .border_t_1()
            .border_color(theme.colors.border_light)
            .child(
                div()
                    .mr(px(4.))
                    .text_size(theme.scale.text.xs)
                    .text_color(theme.colors.text_tertiary)
                    .child(t!("appearancePicker.color")),
            )
            .children(swatches)
    }

    fn render_swatch(
        &self,
        index: usize,
        color: Option<TextColor>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let ink = color.map_or(theme.colors.text_tertiary, |color| color.resolve(theme));
        let label = color.map_or_else(|| t!("appearancePicker.defaultColor"), TextColor::label);
        div()
            .id(("swatch", index))
            .flex_none()
            .size(px(SWATCH))
            .rounded(px(SWATCH / 2.))
            .map(|swatch| match color {
                Some(_) => swatch.bg(ink),
                None => swatch.border(px(1.5)).border_color(ink),
            })
            .when(self.color == color, |swatch| {
                let gap = theme.colors.floating_surface_bg;
                swatch.shadow(vec![ring(3.5, ink), ring(2., gap)])
            })
            .on_click(cx.listener(move |picker, _, _, cx| picker.set_color(color, cx)))
            .hinted(label)
    }
}

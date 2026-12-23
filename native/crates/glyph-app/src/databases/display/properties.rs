use std::rc::Rc;

use glyph_core::api::DatabaseColumn;
use gpui::{AnyElement, App, Context, FontWeight, Role, SharedString, Window, div, prelude::*, px};

use super::{
    DisplayPanel,
    chips::{
        CARD_FIELDS, PropertyChip, card_field_chips, column_chips, default_columns,
        toggled_card_fields,
    },
    controls::text_action,
};
use crate::{
    assets::IconName,
    databases::state::ActiveView,
    t,
    theme::ActiveTheme as _,
    ui::{FocusRing as _, Hinted as _, HoverFill, HoverFilled as _, Icon, Named as _},
};

const PINNED_OPACITY: f32 = 0.5;
const CHECK_SIZE: f32 = 15.;
const CHECK_STROKE: f32 = 3.;

type Toggle<T> = Rc<dyn Fn(T, bool, &mut Window, &mut App)>;

fn render_chip<T: Clone + 'static>(
    index: usize,
    chip: PropertyChip<T>,
    toggle: Toggle<T>,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let colors = theme.colors;
    let row = div()
        .flex()
        .min_w_0()
        .h(px(28.))
        .items_center()
        .gap(px(8.))
        .px(px(6.))
        .rounded(theme.radius.md)
        .text_color(colors.text_primary);
    if chip.grouped {
        let hint = t!("collections.viewOptions.groupedBy");
        return row
            .col_span_full()
            .text_color(colors.text_tertiary)
            .child(Icon::new(IconName::LayerIcon).size(theme.scale.icon.md))
            .child(div().min_w_0().truncate().child(chip.label))
            .child(
                div()
                    .ml_auto()
                    .flex_none()
                    .text_size(theme.scale.text.xs)
                    .child(hint),
            )
            .into_any_element();
    }
    let check = div()
        .flex()
        .flex_none()
        .size(px(CHECK_SIZE))
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .map(|check| match chip.enabled {
            true => check.bg(colors.interactive_accent).child(
                Icon::new(IconName::Tick02Icon)
                    .stroke(CHECK_STROKE)
                    .size(px(CHECK_SIZE))
                    .color(colors.text_inverse),
            ),
            false => check.border(px(1.5)).border_color(colors.text_tertiary),
        });
    let (enabled, value) = (chip.enabled, chip.value);
    row.id(("property", index))
        .named(Role::CheckBox, chip.label.clone())
        .switched(enabled)
        .relative()
        .when(!(chip.pinned && enabled), |row| {
            row.hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
        })
        .child(check)
        .child(div().min_w_0().truncate().child(chip.label.clone()))
        .map(|row| {
            if chip.pinned && enabled {
                return row.opacity(PINNED_OPACITY);
            }
            row.tab_index(0)
                .inner_focus_ring(cx)
                .on_click(move |_, window, cx| toggle(value.clone(), !enabled, window, cx))
        })
        .hinted(chip.label)
        .into_any_element()
}

impl DisplayPanel {
    fn render_section<T: Clone + 'static>(
        &self,
        title: SharedString,
        chips: Vec<PropertyChip<T>>,
        toggle: Toggle<T>,
        (show_all, reset): (
            impl Fn(&Self, &mut App) + 'static,
            impl Fn(&Self, &mut App) + 'static,
        ),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let some_hidden = chips.iter().any(|chip| !chip.enabled);
        let show_all = some_hidden.then(|| {
            let show = cx.listener(move |panel, _, _, cx| show_all(panel, cx));
            text_action("show-all", t!("collections.viewOptions.showAll"), cx, show)
        });
        let reset = cx.listener(move |panel, _, _, cx| reset(panel, cx));
        let reset = text_action("reset", t!("collections.viewOptions.reset"), cx, reset);
        let chips = chips.into_iter().enumerate();
        let chips: Vec<_> = chips
            .map(|(index, chip)| render_chip(index, chip, toggle.clone(), cx))
            .collect();
        let theme = cx.theme();
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .pt(px(10.))
            .px(px(14.))
            .pb(px(12.))
            .border_t_1()
            .border_color(theme.colors.border_light)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .text_size(theme.scale.text.xs)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.colors.text_tertiary)
                    .child(title)
                    .child(div().flex().gap(px(12.)).children(show_all).child(reset)),
            )
            .child(
                div()
                    .grid()
                    .grid_cols(2)
                    .gap_x(px(12.))
                    .gap_y(px(2.))
                    .mx(px(-6.))
                    .children(chips),
            )
            .into_any_element()
    }

    fn set_columns(&self, columns: Vec<DatabaseColumn>, cx: &mut App) {
        self.collections.update(cx, |collections, cx| {
            collections.change_view(move |view| view.columns.clone_from(&columns), cx);
        });
    }

    fn set_card_fields(&self, fields: Vec<String>, cx: &mut App) {
        self.collections.update(cx, |collections, cx| {
            collections.change_view(move |view| view.board_card_fields.clone_from(&fields), cx);
        });
    }

    pub(super) fn render_properties(
        &self,
        active: &Rc<ActiveView>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match active.is_board() {
            true => self.render_card_fields(active, cx),
            false => self.render_columns(active, cx),
        }
    }

    fn render_columns(&self, active: &Rc<ActiveView>, cx: &mut Context<Self>) -> AnyElement {
        let configured = active.view.columns.clone();
        let chips = column_chips(&configured, &active.columns, active.group.as_ref());
        let mut all = configured;
        for chip in &chips {
            if !all.iter().any(|column| column.id == chip.value.id) {
                all.push(chip.value.clone());
            }
        }
        for column in &mut all {
            column.visible = true;
        }
        let collections = self.collections.clone();
        let toggle: Toggle<DatabaseColumn> = Rc::new(move |column, enabled, _, cx| {
            collections.update(cx, |collections, cx| {
                collections.change_view(
                    move |view| {
                        let known = view.columns.iter_mut().find(|known| known.id == column.id);
                        match known {
                            Some(known) => known.visible = enabled,
                            None if enabled => view.columns.push(DatabaseColumn {
                                visible: true,
                                ..column.clone()
                            }),
                            None => {}
                        }
                    },
                    cx,
                );
            });
        });
        self.render_section(
            t!("collections.viewOptions.columns"),
            chips,
            toggle,
            (
                move |panel: &Self, cx: &mut App| panel.set_columns(all.clone(), cx),
                |panel: &Self, cx: &mut App| panel.set_columns(default_columns(), cx),
            ),
            cx,
        )
    }

    fn render_card_fields(&self, active: &Rc<ActiveView>, cx: &mut Context<Self>) -> AnyElement {
        let fields = active.view.board_card_fields.clone();
        let chips = card_field_chips(&fields, active.group.as_ref(), |field| {
            t!(&format!("collections.viewOptions.cardFieldLabels.{field}")).to_string()
        });
        let panel = cx.entity();
        let toggle: Toggle<&'static str> = Rc::new(move |field, enabled, _, cx| {
            let fields = toggled_card_fields(&fields, field, enabled);
            panel.update(cx, |panel, cx| panel.set_card_fields(fields, cx));
        });
        self.render_section(
            t!("collections.viewOptions.cardFields"),
            chips,
            toggle,
            (
                |panel: &Self, cx: &mut App| {
                    panel.set_card_fields(CARD_FIELDS.map(str::to_owned).into(), cx);
                },
                |panel: &Self, cx: &mut App| panel.set_card_fields(Vec::new(), cx),
            ),
            cx,
        )
    }
}

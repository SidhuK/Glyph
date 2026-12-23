use std::sync::Arc;

use glyph_core::api::DatabaseRow;
use gpui::{
    AnyElement, ClickEvent, Context, ElementId, FontWeight, IntoElement, KeyDownEvent, Role,
    SharedString, StyleRefinement, Window, div, prelude::*, px,
};

use super::{ROW_HEIGHT, Table, drag::DraggedRow, layout::Placement, render::Surface};
use crate::{
    theme::{ActiveTheme as _, color::mix, ring},
    ui::{Homes as _, Named as _, carry, followed_focus, keyboard_ring, shows_focus},
};

pub(super) const ROW: &str = "table-row";
const HELD_OPACITY: f32 = 0.3;

impl Table {
    pub(super) fn render_row(
        &self,
        index: usize,
        row: &Arc<DatabaseRow>,
        group: Option<&SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let collections = self.collections.read(cx);
        let path = SharedString::from(row.note_path.clone());
        let is_selected = collections.selected_row() == Some(&path);
        let theme = cx.theme();
        let colors = theme.colors;
        let hovered = colors.bg_primary.blend(colors.bg_hover);
        let active = colors.bg_primary.blend(colors.bg_active);
        let surface = match is_selected {
            true => Surface::still(active),
            false => Surface {
                rest: colors.bg_primary,
                hover: hovered,
            },
        };
        let (over, edge) = (
            mix(colors.interactive_accent, 9., colors.bg_primary),
            mix(colors.interactive_accent, 30., colors.border_light),
        );
        let text = theme.scale.text.sm;
        let is_held = self.is_dragged(&path, group, cx);
        let can_drag = group.is_some()
            && self
                .active()
                .is_some_and(|active| active.view.sorts.is_empty());
        let is_editing = self.editing.is_some();
        let cells = self.render_cells(surface, cx, |table, column, cx| {
            let is_title = column.placement == Placement::Title;
            let column_id = column.column.id.clone();
            let place = SharedString::from(format!("focus-{index}-{column_id}"));
            let within = followed_focus(place, window, cx, move |table, _, cx| {
                table.show_column(&column_id, cx);
            });
            table.return_focus(row, &column.column, &within, window, cx);
            let content = table.render_cell(row, column, is_selected, window, cx);
            let for_test = format!("cell-{}-{}", row.note_path, column.column.id);
            div()
                .id(SharedString::from(column.column.id.clone()))
                .debug_selector(move || for_test)
                .track_focus(&within)
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let acts = match event.keystroke.key.as_str() {
                        "enter" => true,
                        "space" => !is_editing,
                        _ => false,
                    };
                    if acts && !within.is_focused(window) {
                        cx.stop_propagation();
                    }
                })
                .flex()
                .flex_none()
                .items_center()
                .w(column.width)
                .h_full()
                .pl(column.padding_left)
                .pr(column.padding_right)
                .when(is_title, |cell| cell.flex_grow_1())
                .child(content)
                .into_any_element()
        });
        let id = match group {
            Some(group) => format!("row-{group}-{path}"),
            None => format!("row-{path}"),
        };
        let (clicked, opened) = (path.clone(), path.clone());
        let focus = SharedString::from(format!("focus-{index}-{id}"));
        let focus = followed_focus(focus, window, cx, move |table, _, cx| {
            table.show_row(index, cx);
        });
        let focus = focus.tab_stop(true);
        let key = ElementId::from(SharedString::from(id));
        div()
            .id(key.clone())
            .group(ROW)
            .relative()
            .flex()
            .w_full()
            .h(px(ROW_HEIGHT))
            .bg(surface.rest)
            .text_size(text)
            .font_weight(FontWeight::NORMAL)
            .text_color(colors.text_secondary)
            .when(!is_selected, |row| {
                row.hover(move |style| style.bg(hovered))
            })
            .homes(&key, is_held, HELD_OPACITY, cx)
            .named(Role::Row, row.title.clone())
            .aria_selected(is_selected)
            .track_focus(&focus)
            .on_key_down(cx.listener(move |table, event: &KeyDownEvent, _, cx| {
                let modifiers = event.keystroke.modifiers;
                if table.editing.is_some() || modifiers.modified() {
                    return;
                }
                match event.keystroke.key.as_str() {
                    "enter" => table.open(&opened, cx),
                    "space" => table.select(&opened, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .on_click(cx.listener(move |table, event: &ClickEvent, _, cx| {
                if event.is_keyboard() {
                    return;
                }
                match can_drag && event.click_count() > 1 {
                    true => table.open(&clicked, cx),
                    false => table.select(&clicked, cx),
                }
            }))
            .children(cells)
            .when(shows_focus(&focus, window), |row| {
                let ring = div().absolute().inset_0().shadow(vec![keyboard_ring(cx)]);
                row.child(ring)
            })
            .when_some(group.filter(|_| can_drag).cloned(), |element, group| {
                let dragged = DraggedRow {
                    path: path.clone(),
                    title: row.title.clone().into(),
                    group: group.clone(),
                };
                let table = cx.entity().downgrade();
                element
                    .on_drag(dragged, move |dragged, grip, window, cx| {
                        if let Some(table) = table.upgrade() {
                            table.update(cx, |table, _| table.hold(dragged.clone()));
                        }
                        carry(key.clone(), dragged.ghost(), grip, window, cx)
                    })
                    .drag_over::<DraggedRow>(move |mut style: StyleRefinement, _, _, _| {
                        style.box_shadow = Some(vec![ring(1., edge).inset()]);
                        style.bg(over)
                    })
                    .on_drop(cx.listener(move |table, dragged: &DraggedRow, _, cx| {
                        table.drop_row(dragged, group.clone(), Some(path.clone()), cx);
                    }))
            })
            .into_any_element()
    }
}

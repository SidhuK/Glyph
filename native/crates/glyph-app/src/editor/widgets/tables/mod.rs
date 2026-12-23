mod copy;
mod menus;

use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ElementId, MouseButton, Pixels, Point, SharedString, Transformation,
    Window, div, percentage, point, prelude::*, px, size, svg,
};
use markraft_gpui::{PlacedCell, Widget};

use super::Frame;
use crate::{
    assets::IconName,
    t,
    theme::{
        Theme,
        color::{fade, mix},
    },
    ui::{Hinted as _, HoverFill, HoverFilled as _, Menu, show_context_menu},
};
use copy::copy_control;
use menus::{column_menu, row_menu};

const SIDE: Pixels = px(20.);
const OFFSET: Pixels = px(20.);
const EDGE: Pixels = px(10.);

fn ground(theme: &Theme) -> gpui::Hsla {
    fade(theme.colors.bg_primary, 82.)
}

type Open = Rc<dyn Fn(&mut Window, &mut App)>;

fn axis_button(
    id: impl Into<ElementId>,
    theme: &Theme,
    turned: bool,
    label: SharedString,
    open: Open,
) -> AnyElement {
    let colors = theme.colors;
    let hover = mix(colors.bg_primary, 82., colors.bg_hover);
    let ink = fade(colors.text_tertiary, 92.);
    let icon = svg()
        .path(IconName::LocationAdd01Icon.path())
        .size(theme.scale.icon.md)
        .text_color(ink)
        .when(turned, |icon| {
            icon.with_transformation(Transformation::rotate(percentage(0.75)))
        });
    div()
        .id(id)
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme.radius.sm)
        .border_1()
        .border_color(fade(colors.border_light, 82.))
        .bg(ground(theme))
        .hover_fill(HoverFill::new(hover, theme.radius.sm))
        .hover(move |style| style.border_color(colors.border_default))
        .cursor_pointer()
        .block_mouse_except_scroll()
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .on_click(move |_, window, cx| open(window, cx))
        .child(icon)
        .hinted(label)
        .into_any_element()
}

struct Grid {
    cell: PlacedCell,
    bounds: Bounds<Pixels>,
    has_top: bool,
}

fn grids(frame: &Frame<'_>) -> Vec<Grid> {
    let mut grids: Vec<Grid> = Vec::new();
    for cell in frame.lines.iter().filter_map(|line| line.cell) {
        match grids.last_mut() {
            Some(grid) if grid.cell.table == cell.table => {
                grid.bounds = grid.bounds.union(&cell.bounds);
            }
            _ => grids.push(Grid {
                cell,
                bounds: cell.bounds,
                has_top: cell.row == 0,
            }),
        }
    }
    grids
}

fn axis_controls(frame: &Frame<'_>, grids: &[Grid]) -> Option<Vec<Widget>> {
    let caret = frame.facts.selection.end;
    let line = frame
        .lines
        .iter()
        .find(|line| line.cell.is_some() && (line.from..=line.to).contains(&caret))?;
    let cell = line.cell?;
    let grid = grids.iter().find(|grid| grid.cell.table == cell.table)?;
    let theme = &frame.facts.theme;
    let square = |centre: Point<Pixels>| {
        Bounds::new(
            point(centre.x - SIDE / 2., centre.y - SIDE / 2.),
            size(SIDE, SIDE),
        )
    };
    let menu_opener = |menu: fn(&Frame<'_>, PlacedCell) -> Menu, bounds: Bounds<Pixels>| -> Open {
        let (note, facts_menu) = (frame.note.clone(), menu(frame, cell));
        let at = bounds.bottom_left() + point(px(0.), px(4.));
        let menu = std::cell::RefCell::new(Some(facts_menu));
        Rc::new(move |window, cx| {
            let menu = menu.borrow_mut().take();
            if let Some(menu) = menu {
                show_context_menu(menu, at, window, cx);
            }
            note.update(cx, |_, cx| cx.notify());
        })
    };
    let beside = square(point(
        (grid.bounds.left() - OFFSET).max(frame.column.left() - EDGE - SIDE),
        cell.bounds.center().y,
    ));
    let mut widgets = vec![Widget {
        bounds: beside,
        element: axis_button(
            "table-row-options",
            theme,
            true,
            t!("editor:tableControls.rowOptions"),
            menu_opener(row_menu, beside),
        ),
    }];
    if grid.has_top {
        let above = square(point(cell.bounds.center().x, grid.bounds.top() - OFFSET));
        widgets.push(Widget {
            bounds: above,
            element: axis_button(
                "table-column-options",
                theme,
                false,
                t!("editor:tableControls.columnOptions"),
                menu_opener(column_menu, above),
            ),
        });
    }
    Some(widgets)
}

pub fn controls(frame: &Frame<'_>, cx: &App) -> Vec<Widget> {
    if !frame.note.read(cx).shows_tools(cx) {
        return Vec::new();
    }
    let grids = grids(frame);
    let topped = grids.iter().filter(|grid| grid.has_top);
    let mut widgets: Vec<Widget> = topped.map(|grid| copy_control(frame, grid)).collect();
    widgets.extend(axis_controls(frame, &grids).into_iter().flatten());
    widgets
}

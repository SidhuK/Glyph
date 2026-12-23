use gpui::{
    App, Bounds, ClipboardItem, MouseButton, Pixels, SharedString, Window, div, point, prelude::*,
    px,
};
use markraft_core::{Fragment, Slice, kind::Codecs as _};
use markraft_gpui::Widget;

use super::{Grid, OFFSET, SIDE, ground};
use crate::{
    assets::IconName,
    editor::{
        note::NoteEditor,
        text::{NoteCodecs, table_csv, table_tsv},
        widgets::Frame,
    },
    t,
    theme::color::fade,
    ui::{
        Hinted as _, HoverFill, HoverFilled as _, Icon, Menu, MenuItem, Toast, ToastKind,
        show_context_menu,
    },
};

const REACH: Pixels = px(36.);
const COPY_WIDTH: Pixels = px(22.);
const OPTIONS_WIDTH: Pixels = px(16.);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CopyAs {
    Rich,
    Markdown,
    Csv,
    Tsv,
}

fn copy_table(note: &gpui::Entity<NoteEditor>, table: usize, format: CopyAs, cx: &mut App) -> bool {
    note.update(cx, |note, cx| {
        note.edit_view(cx, |view, cx| {
            if format == CopyAs::Rich {
                return view.copy_table_at(table, cx);
            }
            let Some(node) = view.doc().node_at(table) else {
                return false;
            };
            let text = match format {
                CopyAs::Csv => Some(table_csv(&node)),
                CopyAs::Tsv => Some(table_tsv(&node)),
                _ => NoteCodecs::default()
                    .to_markup(&Slice::from_fragment(Fragment::from_node(node))),
            };
            let Some(text) = text else {
                return false;
            };
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            true
        })
    })
}

fn copy_and_tell(
    note: &gpui::Entity<NoteEditor>,
    table: usize,
    format: CopyAs,
    window: &mut Window,
    cx: &mut App,
) {
    if copy_table(note, table, format, cx) {
        Toast::new(ToastKind::Success, t!("editor:tableControls.copied")).show(window, cx);
    } else {
        Toast::error(t!("editor:tableControls.copyFailed")).show(window, cx);
    }
}

fn copy_menu(note: &gpui::Entity<NoteEditor>, table: usize) -> Menu {
    let row = |icon, label, format| {
        let note = note.clone();
        MenuItem::new(label, move |window, cx| {
            copy_and_tell(&note, table, format, window, cx);
        })
        .icon(icon)
    };
    Menu::new()
        .item(row(
            IconName::CodeSimpleIcon,
            t!("editor:tableControls.copyAsMarkdown"),
            CopyAs::Markdown,
        ))
        .item(row(
            IconName::Csv01Icon,
            t!("editor:tableControls.copyAsCsv"),
            CopyAs::Csv,
        ))
        .item(row(
            IconName::Txt01Icon,
            t!("editor:tableControls.copyAsTsv"),
            CopyAs::Tsv,
        ))
}

pub fn copy_control(frame: &Frame<'_>, grid: &Grid) -> Widget {
    let theme = &frame.facts.theme;
    let colors = theme.colors;
    let table = grid.cell.table;
    let zone = Bounds::from_corners(
        point(grid.bounds.left(), grid.bounds.top() - REACH),
        grid.bounds.bottom_right(),
    );
    let group = SharedString::from(format!("table-{table}"));
    let menu_at = point(
        grid.bounds.right() - COPY_WIDTH - OPTIONS_WIDTH,
        grid.bounds.top() - OFFSET + SIDE / 2. + px(4.),
    );
    let button = |id: &'static str, width: Pixels, icon: IconName, side: Pixels| {
        div()
            .id((id, table))
            .flex()
            .items_center()
            .justify_center()
            .w(width)
            .h_full()
            .text_color(fade(colors.text_tertiary, 92.))
            .hover_fill(HoverFill::new(colors.bg_hover, px(0.)))
            .hover(|style| style.text_color(colors.text_primary))
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .child(Icon::new(icon).size(side))
    };
    let (copied, options) = (frame.note.clone(), frame.note.clone());
    let control = div()
        .absolute()
        .top(REACH - OFFSET - SIDE / 2.)
        .right(px(0.))
        .h(SIDE)
        .flex()
        .overflow_hidden()
        .rounded(theme.radius.sm)
        .border_1()
        .border_color(fade(colors.border_light, 82.))
        .bg(ground(theme))
        .invisible()
        .group_hover(group.clone(), |style| style.visible())
        .hover(|style| style.visible())
        .block_mouse_except_scroll()
        .child(
            button(
                "table-copy",
                COPY_WIDTH,
                IconName::Copy01Icon,
                theme.scale.icon.sm,
            )
            .on_click(move |_, window, cx| {
                copy_and_tell(&copied, table, CopyAs::Rich, window, cx);
            })
            .hinted(t!("editor:tableControls.copyTable")),
        )
        .child(
            button(
                "table-copy-options",
                OPTIONS_WIDTH,
                IconName::ArrowDown01Icon,
                theme.scale.icon.xs,
            )
            .border_l_1()
            .border_color(fade(colors.border_light, 82.))
            .on_click(move |_, window, cx| {
                show_context_menu(copy_menu(&options, table), menu_at, window, cx);
            })
            .hinted(t!("editor:tableControls.copyOptions")),
        );
    Widget {
        bounds: zone,
        element: div()
            .id(("table-zone", table))
            .group(group)
            .relative()
            .size_full()
            .child(control)
            .into_any_element(),
    }
}

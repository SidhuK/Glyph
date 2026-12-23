use gpui::{
    AnyElement, App, Div, FontWeight, IntoElement, Role, SharedString, Window, div, prelude::*, px,
    relative,
};

use crate::{
    t,
    theme::{ActiveTheme as _, ring},
    ui::Named as _,
};

const TILE_WIDTH: f32 = 180.;
const LANES: [usize; 3] = [2, 1, 3];
const ROWS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Board,
    Table,
}

impl Layout {
    pub fn id(self) -> &'static str {
        match self {
            Self::Board => "board",
            Self::Table => "table",
        }
    }

    pub fn label(self) -> SharedString {
        match self {
            Self::Board => t!("collections.viewMenu.board"),
            Self::Table => t!("collections.viewMenu.table"),
        }
    }

    fn hint(self) -> SharedString {
        match self {
            Self::Board => t!("collections.creator.boardHint"),
            Self::Table => t!("collections.creator.tableHint"),
        }
    }

    fn art(self, cx: &App) -> Div {
        let theme = cx.theme();
        let colors = theme.colors;
        let frame = div()
            .flex()
            .gap(px(5.))
            .h(px(76.))
            .p(px(8.))
            .rounded(theme.radius.md)
            .bg(colors.bg_inset);
        match self {
            Self::Board => frame.children(LANES.map(|cards| {
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap(px(4.))
                    .children((0..cards).map(|_| {
                        div()
                            .h(px(12.))
                            .rounded(px(3.))
                            .bg(colors.bg_primary)
                            .shadow(vec![ring(0.5, colors.border_default)])
                    }))
            })),
            Self::Table => frame.flex_col().children((0..ROWS).map(|row| {
                div().h(px(7.)).rounded(px(2.)).bg(match row {
                    0 => colors.text_tertiary.opacity(0.6),
                    _ => colors.border_default,
                })
            })),
        }
    }
}

pub fn layout_tile(
    layout: Layout,
    selected: bool,
    cx: &App,
    on_select: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let theme = cx.theme();
    let colors = theme.colors;
    let shadow = match selected {
        true => vec![
            ring(4., colors.state_selected),
            ring(1.5, colors.interactive_accent),
        ],
        false => vec![ring(1., colors.border_default)],
    };
    let strong = colors.border_strong;
    div()
        .id(layout.id())
        .named(Role::RadioButton, layout.label())
        .switched(selected)
        .flex()
        .flex_col()
        .w(px(TILE_WIDTH))
        .p(px(10.))
        .line_height(relative(1.))
        .rounded(theme.radius.lg)
        .bg(colors.bg_primary)
        .shadow(shadow)
        .when(!selected, |tile| {
            tile.hover(move |mut style| {
                style.box_shadow = Some(vec![ring(1., strong)]);
                style
            })
        })
        .tab_index(0)
        .on_click(on_select)
        .child(layout.art(cx))
        .child(
            div()
                .mt(px(9.))
                .text_size(theme.scale.text.sm)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colors.text_primary)
                .child(layout.label()),
        )
        .child(
            div()
                .text_size(theme.scale.text.xs)
                .text_color(colors.text_tertiary)
                .child(layout.hint()),
        )
        .into_any_element()
}

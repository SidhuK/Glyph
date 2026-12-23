use gpui::{Context, Entity, IntoElement, Window, div, prelude::*, px};

use super::{
    Shell, ShellContext, ShellSettings,
    columns::{Columns, open_panel},
    panes::{FRAME_GAP, PaneArea},
    registry,
    steady::{Steady, filling},
};
use crate::{
    theme::{
        ActiveTheme as _, SidebarColors as _,
        color::fade,
        motion::{Curve, PANEL},
    },
    ui::{ResizeHandle, ResizesPanes as _, animate},
};

const LIST_HANDLE: &str = "list-resize";
const PEEK_INSET: f32 = 12.;
const PEEK_SHARE: f32 = 0.48;
const PEEK_WIDTH: f32 = 520.;
const PANEL_HANDLE: &str = "panel-resize";

impl Shell {
    pub(super) fn render_main_area(
        &mut self,
        context: &ShellContext,
        panes: Entity<PaneArea>,
        columns: Columns,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let list = self.render_list(context, columns, window, cx);
        let panel = self
            .render_panel(context, columns, window, cx)
            .into_any_element();
        let peek = self.render_peek(context, window, cx);
        let theme = cx.theme();
        let framed = theme.is_framed();
        let corner = if framed { theme.radius.lg } else { px(0.) };
        let canvas = div()
            .relative()
            .flex()
            .size_full()
            .overflow_hidden()
            .bg(theme.colors.bg_canvas)
            .when(framed, |canvas| {
                canvas.rounded(corner).shadow(theme.canvas_shadow())
            })
            .children(list)
            .child(panes)
            .children(peek);
        let (list_layout, panel_layout) = (context.layout.clone(), context.layout.clone());
        div()
            .id("main-area")
            .flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .when(!framed && theme.settings.translucent, |area| {
                area.border_l_1()
                    .border_color(fade(theme.colors.border_light, 62.))
            })
            .on_pane_resize(LIST_HANDLE, move |position, _, _, cx| {
                list_layout.update(cx, |layout, cx| layout.resize_list(position.x, cx));
            })
            .on_pane_resize(PANEL_HANDLE, move |position, size, _, cx| {
                let width = size.width - position.x;
                panel_layout.update(cx, |layout, cx| layout.resize_panel(width, cx));
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .when(framed, |area| area.p(px(FRAME_GAP)))
                    .child(canvas),
            )
            .child(panel)
    }

    fn render_peek(
        &mut self,
        context: &ShellContext,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let zen = ShellSettings::get(cx).zen;
        let peeked = context.navigation.read(cx).peeked().cloned();
        self.peek.retain(|path| Some(path) == peeked.as_ref());
        let path = peeked.filter(|_| !zen && context.settings(cx).ui.note_side_peek)?;
        let view = self.peek.get(path.clone(), || {
            registry::side_peek(context, path, window, cx)
        })?;
        Some(
            div()
                .absolute()
                .top(px(PEEK_INSET))
                .right(px(PEEK_INSET))
                .bottom(px(PEEK_INSET))
                .w(gpui::relative(PEEK_SHARE))
                .max_w(px(PEEK_WIDTH))
                .child(view),
        )
    }

    fn render_list(
        &mut self,
        context: &ShellContext,
        columns: Columns,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let width = columns.list?;
        let list = registry::list(cx)?;
        let view = self.list.get((), || {
            let view = (list.build)(context, window, cx);
            Some(Steady::new(view, context, cx).into())
        })?;
        let theme = cx.theme();
        let layout = context.layout.clone();
        Some(
            div()
                .flex()
                .flex_none()
                .h_full()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .w(width)
                        .h_full()
                        .overflow_hidden()
                        .bg(theme.colors.bg_primary)
                        .when(theme.is_framed(), |list| list.rounded_l(theme.radius.lg))
                        .border_r_1()
                        .border_color(theme.colors.border_default)
                        .child(view.cached(filling())),
                )
                .child(
                    ResizeHandle::new(LIST_HANDLE, gpui::Axis::Horizontal).on_reset(
                        move |_, _, cx| {
                            layout.update(cx, |layout, cx| {
                                layout.resize_list(super::layout::LIST.initial, cx)
                            });
                        },
                    ),
                ),
        )
    }

    fn render_panel(
        &mut self,
        context: &ShellContext,
        columns: Columns,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let sizes = context.layout.read(cx).sizes();
        let width = columns.panel.unwrap_or(sizes.panel_width);
        let open = open_panel(context, cx);
        let shown = animate(
            "right-panel",
            if open.is_some() { 1. } else { 0. },
            (PANEL, Curve::Ease),
            window,
            cx,
        );
        if let Some(open) = open {
            self.last_panel = Some(open);
        }
        let view = self.last_panel.filter(|_| shown > 0.).and_then(|id| {
            self.panels
                .get(id, || registry::panel_view(id, context, window, cx))
        });
        let theme = cx.theme();
        let framed = theme.is_framed();
        let layout = context.layout.clone();
        div().flex().flex_none().h_full().children(view.map(|view| {
            div()
                .flex()
                .h_full()
                .child(
                    ResizeHandle::new(PANEL_HANDLE, gpui::Axis::Horizontal).on_reset(
                        move |_, _, cx| {
                            let initial = super::layout::PANEL.initial;
                            layout.update(cx, |layout, cx| layout.resize_panel(initial, cx));
                        },
                    ),
                )
                .child(
                    div()
                        .w(width * shown)
                        .h_full()
                        .overflow_hidden()
                        .when(!framed, |panel| {
                            panel
                                .bg(theme.colors.bg_primary)
                                .border_l_1()
                                .border_color(theme.colors.border_light)
                        })
                        .child(div().w(width).h_full().child(if framed {
                            view.in_sidebar_colors().into_any_element()
                        } else {
                            view.into_any_element()
                        })),
                )
        }))
    }
}

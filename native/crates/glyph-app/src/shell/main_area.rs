use gpui::{Context, IntoElement, Window, div, prelude::*, px};

use super::{
    Shell, ShellContext, empty_state::MainEmptyState, header::FRAME_GAP, layout::ShellLayout,
    registry, slots::ViewKey,
};
use crate::{
    theme::{
        ActiveTheme as _,
        color::fade,
        motion::{Curve, PANEL},
    },
    ui::{ResizeHandle, ResizesPanes as _, animate},
};

const LIST_HANDLE: &str = "list-resize";
const PANEL_HANDLE: &str = "panel-resize";

impl Shell {
    pub(super) fn render_main_area(
        &mut self,
        context: &ShellContext,
        sidebar_collapsed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let list = self.render_list(context, window, cx);
        let has_list = list.is_some();
        let header = self
            .render_header(context, sidebar_collapsed && !has_list, window, cx)
            .into_any_element();
        let content = self.render_location(context, window, cx).into_any_element();
        let panel = self.render_panel(context, window, cx).into_any_element();
        let theme = cx.theme();
        let framed = theme.is_framed();
        let corner = if framed { theme.radius.lg } else { px(0.) };
        let surface = match context.navigation.read(cx).current() {
            Some(_) => theme.colors.bg_primary,
            None => theme.colors.bg_canvas,
        };
        let canvas = div()
            .flex()
            .size_full()
            .overflow_hidden()
            .bg(theme.colors.bg_canvas)
            .when(framed, |canvas| {
                canvas.rounded(corner).shadow(theme.canvas_shadow())
            })
            .children(list)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .bg(surface)
                    .rounded_r(corner)
                    .when(!has_list, |main| main.rounded_l(corner))
                    .child(header)
                    .child(content),
            );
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

    fn render_list(
        &mut self,
        context: &ShellContext,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let location = context.navigation.read(cx).current();
        let list = registry::list(cx).filter(|list| (list.shown)(location.as_ref(), cx))?;
        let view = self
            .list
            .get((), || Some((list.build)(context, window, cx)))?;
        let width = context.layout.read(cx).sizes().list_width;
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
                        .child(view),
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

    fn render_location(
        &mut self,
        context: &ShellContext,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let Some(location) = context.navigation.read(cx).current() else {
            return MainEmptyState.into_any_element();
        };
        let pane = context
            .navigation
            .read(cx)
            .tabs()
            .focused_pane_id()
            .to_owned();
        let view = self
            .locations
            .get(ViewKey::new(location.clone(), &pane), || {
                registry::location_view(&location, context, window, cx)
            });
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .children(view)
            .into_any_element()
    }

    fn render_panel(
        &mut self,
        context: &ShellContext,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let location = context.navigation.read(cx).current();
        let layout: &ShellLayout = context.layout.read(cx);
        let width = layout.sizes().panel_width;
        let open = layout.panel().filter(|open| {
            registry::panels(location.as_ref(), cx)
                .iter()
                .any(|panel| panel.id == *open)
        });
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
                        .child(div().w(width).h_full().child(view)),
                )
        }))
    }
}

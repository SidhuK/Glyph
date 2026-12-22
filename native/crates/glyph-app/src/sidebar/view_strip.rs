use gpui::{Anchor, Context, FontWeight, IntoElement, Window, div, prelude::*, px, relative};

use super::{Sidebar, SidebarView};
use crate::{
    assets::IconName,
    shell::sidebar_menu,
    t,
    theme::{
        ActiveTheme as _,
        motion::{Curve, SPRING_SMOOTH},
    },
    ui::{DropdownMenu, FocusRing as _, Hinted as _, Icon, IconButton, animate},
};

const TAB: f32 = 26.;
const TAB_GAP: f32 = 2.;

impl Sidebar {
    pub(super) fn render_view_strip(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let active = self.context.sidebar.read(cx).view();
        let position = SidebarView::ALL.iter().position(|view| *view == active);
        let offset = position.unwrap_or_default() as f32 * (TAB + TAB_GAP);
        let offset = animate(
            "sidebar-view",
            offset,
            (SPRING_SMOOTH, Curve::SpringSmooth),
            window,
            cx,
        );
        let tabs = SidebarView::ALL.map(|view| self.render_tab(view, view == active, cx));
        let menu = sidebar_menu(active, cx).map(|build| {
            let context = self.context.clone();
            let theme = cx.theme();
            DropdownMenu::new(
                "sidebar-view-menu",
                IconButton::new("sidebar-view-menu-trigger", IconName::MoreHorizontalIcon)
                    .size(px(24.))
                    .icon_size(theme.scale.icon.md)
                    .color(theme.colors.text_secondary)
                    .hint(t!("sidebar.fileTreeOptions")),
                move |window, cx| build(&context, window, cx),
            )
            .anchor(Anchor::TopRight)
        });
        let theme = cx.theme();
        div()
            .flex()
            .flex_none()
            .h(px(28.))
            .mt(px(14.))
            .mx(px(8.))
            .mb(px(2.))
            .pl(px(9.))
            .items_center()
            .gap(px(4.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(theme.scale.text.xs2)
                    .line_height(relative(1.25))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.colors.text_secondary)
                    .child(active.label()),
            )
            .children(menu)
            .child(
                div()
                    .relative()
                    .flex()
                    .gap(px(TAB_GAP))
                    .child(
                        div()
                            .absolute()
                            .left(px(offset))
                            .size(px(TAB))
                            .rounded(theme.radius.md)
                            .bg(theme.colors.state_on),
                    )
                    .children(tabs),
            )
    }

    fn render_tab(
        &self,
        view: SidebarView,
        active: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        let state = self.context.sidebar.clone();
        div()
            .id(("sidebar-view", view as usize))
            .relative()
            .flex()
            .flex_none()
            .size(px(TAB))
            .items_center()
            .justify_center()
            .rounded(theme.radius.md)
            .cursor_pointer()
            .text_color(if active {
                colors.text_primary
            } else {
                colors.text_secondary
            })
            .when(!active, |tab| {
                tab.hover(move |style| style.bg(colors.bg_hover).text_color(colors.text_primary))
            })
            .focus_ring(cx)
            .child(Icon::new(view.icon()).size(theme.scale.icon.md))
            .on_click(move |_, _, cx| state.update(cx, |state, cx| state.show(view, cx)))
            .hinted(view.label())
    }
}

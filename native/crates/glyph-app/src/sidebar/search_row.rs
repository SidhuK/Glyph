use gpui::{App, FontWeight, IntoElement, Role, div, prelude::*, px, relative};

use super::Sidebar;
use crate::{
    assets::IconName,
    commands::{Command, RunCommand, shortcut_for},
    t,
    theme::{ActiveTheme as _, color::mix},
    ui::{FocusRing as _, Icon, Named as _},
};

impl Sidebar {
    pub(super) fn render_search_row(&self, cx: &App) -> impl IntoElement + use<> {
        let shortcut = shortcut_for(Command::OpenCommandPalette, cx)
            .or_else(|| shortcut_for(Command::QuickOpen, cx));
        let theme = cx.theme();
        let colors = theme.colors;
        let pressed = mix(colors.bg_primary, 92., colors.bg_secondary);
        div()
            .id("sidebar-search")
            .flex()
            .flex_none()
            .min_h(px(30.))
            .my(px(2.))
            .py(px(6.))
            .pl(px(9.))
            .pr(px(8.))
            .items_center()
            .gap(px(7.))
            .rounded(theme.radius.r8)
            .border_1()
            .border_color(colors.border_light)
            .bg(colors.bg_primary)
            .text_size(theme.scale.text.base)
            .text_color(colors.text_tertiary)
            .cursor_pointer()
            .hover(move |style| style.border_color(colors.border_default))
            .active(move |style| style.bg(pressed))
            .named(Role::Button, t!("sidebar.search"))
            .tab_index(0)
            .inner_focus_ring(cx)
            .child(Icon::new(IconName::SearchIcon).size(theme.scale.icon.sm))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(t!("sidebar.searchPlaceholder")),
            )
            .children(shortcut.map(|shortcut| {
                div()
                    .flex()
                    .flex_none()
                    .min_h(px(18.))
                    .ml(px(4.))
                    .px(px(5.))
                    .py(px(2.))
                    .line_height(relative(1.))
                    .items_center()
                    .bg(colors.bg_secondary)
                    .border_1()
                    .border_color(colors.border_light)
                    .rounded(theme.radius.md)
                    .text_size(theme.scale.text.xs2)
                    .font_weight(FontWeight::MEDIUM)
                    .child(shortcut.label())
            }))
            .on_click(|_, window, cx| {
                window.dispatch_action(Box::new(RunCommand(Command::OpenSearchPalette)), cx)
            })
    }
}

use glyph_core::rel_path::basename;
use gpui::{
    App, Context, FontWeight, IntoElement, MouseButton, MouseDownEvent, Role, SharedString, Window,
    div, prelude::*, px, relative,
};

use super::{Sidebar, SidebarView};
use crate::{
    assets::IconName,
    shell::sidebar_menu,
    t,
    theme::{ActiveTheme as _, motion::GLIDE},
    ui::{
        DropdownMenu, FocusRing as _, Hinted as _, HoverFill, HoverFilled as _, IconButton, Menu,
        MenuItem, appearance_glyph, hovering, show_context_menu, sprung,
    },
};

const TAB: f32 = 26.;
const TAB_GAP: f32 = 2.;
const SETTLED: f32 = 0.1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ViewTab {
    pub view: SidebarView,
    pub folder: Option<SharedString>,
}

impl Sidebar {
    pub(super) fn render_view_strip(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let tab = self.tab(cx);
        let active = tab.view;
        let offset = self.tab_order(&tab, cx) as f32 * (TAB + TAB_GAP);
        let title = match &tab.folder {
            Some(folder) => basename(folder).to_owned().into(),
            None => active.label(),
        };
        let offset = sprung(
            "sidebar-view",
            offset,
            GLIDE.with_epsilon(SETTLED),
            window,
            cx,
        );
        let folder_tabs = self.context.settings(cx).ui.sidebar_folder_tabs.iter();
        let shown: Vec<_> = SidebarView::ALL
            .into_iter()
            .map(|view| ViewTab { view, folder: None })
            .chain(folder_tabs.map(|folder| ViewTab {
                view: SidebarView::Files,
                folder: Some(folder.clone().into()),
            }))
            .collect();
        let tabs: Vec<_> = shown
            .into_iter()
            .enumerate()
            .map(|(index, shown)| {
                let is_active = shown == tab;
                self.render_tab(index, shown, is_active, window, cx)
            })
            .collect();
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
                    .child(title),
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
        index: usize,
        tab: ViewTab,
        active: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let hover = hovering(("sidebar-view-hover", index), window, cx);
        let theme = cx.theme();
        let colors = theme.colors;
        let context = self.context.clone();
        let picked = tab.folder.as_ref().and_then(|folder| {
            let icon = context.files.read(cx).appearance(folder)?.icon.clone()?;
            appearance_glyph(&icon)
        });
        let icon = picked.unwrap_or_else(|| tab.view.icon().into());
        let title = tab.folder.clone().unwrap_or_else(|| tab.view.label());
        let menu = tab.folder.clone().map(|folder| {
            let context = context.clone();
            move |event: &MouseDownEvent, window: &mut Window, cx: &mut App| {
                let (context, folder) = (context.clone(), folder.clone());
                let label = t!("sidebar.removeFolderTab", folder = basename(&folder));
                let menu = Menu::new().item(MenuItem::new(label, move |window, cx| {
                    context.toggle_folder_tab(&folder, window, cx);
                }));
                show_context_menu(menu, event.position, window, cx);
            }
        });
        div()
            .id(("sidebar-view", index))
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
                hover.ink(colors.text_secondary, colors.text_primary)
            })
            .child(hover.marker())
            .when(!active, |tab| {
                tab.hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
            })
            .role(Role::Tab)
            .aria_selected(active)
            .tab_index(0)
            .inner_focus_ring(cx)
            .child(icon.size(theme.scale.icon.md))
            .on_click(move |_, _, cx| match &tab.folder {
                Some(folder) => context.show_folder_tab(folder, cx),
                None => context.show_sidebar_view(tab.view, cx),
            })
            .when_some(menu, |tab, menu| {
                tab.on_mouse_down(MouseButton::Right, menu)
            })
            .hinted(title)
    }

    pub(super) fn tab(&self, cx: &App) -> ViewTab {
        let sidebar = self.context.sidebar.read(cx);
        ViewTab {
            view: sidebar.view(),
            folder: sidebar.folder_tab().cloned(),
        }
    }

    pub(super) fn tab_order(&self, tab: &ViewTab, cx: &App) -> usize {
        let tabs = &self.context.settings(cx).ui.sidebar_folder_tabs;
        let folder = tab.folder.as_ref().and_then(|folder| {
            let index = tabs.iter().position(|tab| tab == folder.as_ref())?;
            Some(SidebarView::ALL.len() + index)
        });
        folder.unwrap_or_else(|| {
            let position = SidebarView::ALL.iter().position(|view| *view == tab.view);
            position.unwrap_or_default()
        })
    }
}

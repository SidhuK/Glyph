use glyph_core::{
    api::LicenseMode,
    settings::{SETTINGS_TAB_GROUPS, SettingsTab, SettingsTabGroup, space_display_name},
};
use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement, MouseButton, Role, SharedString, Window,
    div, prelude::*, px, relative,
};

use super::dialog::SettingsDialog;
use crate::{
    assets::IconName,
    commands::{Command, RunCommand},
    i18n::AppText,
    licensing::License,
    shell::shell_in,
    t,
    theme::{ActiveTheme as _, SidebarColors as _, SidebarPalette},
    ui::{
        FocusRing as _, HoverFill, HoverFilled as _, Icon, IconButton, KeyHint, Named as _,
        RevealsFocus as _, bare_input, follows_focus,
    },
};

pub(super) const NAV_WIDTH: f32 = 212.;
const DIMMED: f32 = 0.4;

fn tab_icon(tab: SettingsTab) -> IconName {
    match tab {
        SettingsTab::General => IconName::Settings01Icon,
        SettingsTab::Appearance => IconName::Sun03Icon,
        SettingsTab::Typography => IconName::TextFontIcon,
        SettingsTab::Sidebar => IconName::SidebarLeftIcon,
        SettingsTab::Folio => IconName::BookOpen01Icon,
        SettingsTab::Editor => IconName::PencilEdit02Icon,
        SettingsTab::Shortcuts => IconName::CommandIcon,
        SettingsTab::About => IconName::InformationCircleIcon,
        SettingsTab::Developer => IconName::CodeSquareIcon,
        SettingsTab::Space => IconName::CubeIcon,
        SettingsTab::Attachments => IconName::Attachment01Icon,
        SettingsTab::Git => IconName::GitBranchIcon,
        SettingsTab::Ai => IconName::AiBrain04Icon,
        SettingsTab::Experimental => IconName::TestTubeIcon,
    }
}

fn heading(group: &SettingsTabGroup, space: Option<&SharedString>) -> SharedString {
    match space.filter(|_| group.id == "workspace") {
        Some(space) => t!(
            "settings.general:nav.groupSpace",
            name = space_display_name(space)
        ),
        None => t!(&format!("settings.general:{}", group.heading_key)),
    }
}

impl SettingsDialog {
    fn search_field(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        use gpui::Focusable as _;
        let is_empty = self.query(cx).is_empty();
        let is_focused = self.search.focus_handle(cx).is_focused(window);
        let theme = cx.theme();
        let colors = theme.colors;
        let trailing = if is_empty {
            let keys = vec![SharedString::from("⌘"), SharedString::from("F")];
            KeyHint::new(keys)
                .ink(colors.text_tertiary)
                .into_any_element()
        } else {
            IconButton::new("clear-settings-search", IconName::Cancel01Icon)
                .size(px(20.))
                .icon_size(theme.scale.icon.sm)
                .hint(t!("settings.general:nav.clearSearchAriaLabel"))
                .on_click(cx.listener(|dialog, _, window, cx| dialog.clear_query(window, cx)))
                .into_any_element()
        };
        let (fill, border) = if is_focused {
            (colors.bg_primary, colors.interactive_accent)
        } else {
            (colors.search_field_bg, colors.border_light)
        };
        div().px(px(10.)).pb(px(6.)).child(
            div()
                .flex()
                .h(px(28.))
                .items_center()
                .gap(px(6.))
                .pl(px(8.))
                .pr(px(6.))
                .rounded(theme.radius.md)
                .bg(fill)
                .border_1()
                .border_color(border)
                .child(
                    Icon::new(IconName::Search01Icon)
                        .size(theme.scale.icon.sm)
                        .color(colors.text_tertiary),
                )
                .child(bare_input(&self.search).text_size(theme.scale.text.sm))
                .child(trailing),
        )
    }

    fn tab_button(
        &self,
        tab: SettingsTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_active = self.active_tab(cx) == tab;
        let filter = self.rows.read(cx).filter.as_ref();
        let is_dimmed = filter.is_some_and(|filter| !filter.has_tab(tab));
        let name: &'static str = tab.as_str();
        let place = div().flex_none().reveals_focus(name, window, cx);
        let theme = cx.theme();
        let colors = theme.colors;
        let button = div()
            .id(name)
            .named(Role::Tab, tab.label(&AppText))
            .aria_selected(is_active)
            .debug_selector(move || format!("settings-tab-{name}"))
            .flex()
            .flex_none()
            .h(px(30.))
            .px(px(8.))
            .items_center()
            .gap(px(9.))
            .rounded(theme.radius.md)
            .text_size(theme.scale.text.sm)
            .text_color(colors.text_primary)
            .tab_index(0)
            .inner_focus_ring(cx)
            .when(is_active, |button| button.bg(colors.bg_active))
            .when(!is_active, |button| {
                button.hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
            })
            .when(is_dimmed, |button| button.opacity(DIMMED))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .w(px(18.))
                    .items_center()
                    .justify_center()
                    .child(Icon::new(tab_icon(tab)).size(theme.scale.icon.md).color(
                        if is_active {
                            colors.text_primary
                        } else {
                            colors.text_secondary
                        },
                    )),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .line_height(relative(1.35))
                    .child(tab.label(&AppText)),
            )
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(cx.listener(move |dialog, _, _, cx| dialog.show(tab, cx)));
        place.child(button).into_any_element()
    }

    fn group(
        &self,
        group: &SettingsTabGroup,
        space: Option<&SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tabs = group.tabs.iter().filter(|tab| Self::is_visible(**tab, cx));
        let tabs: Vec<_> = tabs.copied().collect();
        let tabs: Vec<_> = tabs
            .into_iter()
            .map(|tab| self.tab_button(tab, window, cx))
            .collect();
        let theme = cx.theme();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .h(px(26.))
                    .px(px(8.))
                    .items_center()
                    .text_size(theme.scale.text.xs)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.colors.text_tertiary)
                    .child(div().min_w_0().truncate().child(heading(group, space))),
            )
            .children(tabs)
            .into_any_element()
    }

    pub(super) fn nav(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let _palette = SidebarPalette::enter(cx);
        let shell = shell_in(window, cx);
        let space = shell.and_then(|shell| Some(shell.read(cx).context()?.space.clone()));
        let groups: Vec<_> = SETTINGS_TAB_GROUPS
            .iter()
            .map(|group| self.group(group, space.as_ref(), window, cx))
            .collect();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(NAV_WIDTH))
            .h_full()
            .pt(px(14.))
            .rounded_l(cx.theme().radius.xl)
            .bg(cx.theme().colors.bg_sidebar)
            .border_r(px(0.5))
            .border_color(cx.theme().colors.border_light)
            .child(self.search_field(window, cx))
            .child(
                div()
                    .id("settings-tabs")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .gap(px(8.))
                    .px(px(10.))
                    .pt(px(2.))
                    .pb(px(12.))
                    .overflow_y_scroll()
                    .track_scroll(&self.nav_scroll)
                    .children(groups)
                    .child(follows_focus(&self.nav_scroll)),
            )
            .child(footer(cx))
            .in_sidebar_colors()
    }
}

fn footer(cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let colors = theme.colors;
    let is_community =
        License::status(cx).is_some_and(|status| status.mode == LicenseMode::CommunityBuild);
    let label = if is_community {
        t!("settings.general:nav.buyLicense")
    } else {
        t!("settings.general:nav.sendFeedback")
    };
    div()
        .flex()
        .flex_none()
        .px(px(10.))
        .pt(px(4.))
        .pb(px(12.))
        .child(
            div()
                .id("settings-footer-link")
                .named_link(label.clone())
                .flex()
                .h(px(24.))
                .px(px(6.))
                .items_center()
                .gap(px(4.))
                .rounded(theme.radius.md)
                .text_size(theme.scale.text.xs)
                .text_color(colors.text_tertiary)
                .hover(move |style| style.text_color(colors.text_secondary).underline())
                .tab_index(0)
                .inner_focus_ring(cx)
                .child(div().min_w_0().truncate().child(label))
                .child(Icon::new(IconName::ArrowUpRight01Icon).size(theme.scale.icon.sm))
                .on_click(move |_, window, cx| {
                    let command = if is_community {
                        Command::BuyGlyphLicense
                    } else {
                        Command::OpenGlyphDiscord
                    };
                    window.dispatch_action(Box::new(RunCommand(command)), cx);
                }),
        )
}

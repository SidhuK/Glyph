mod create_row;
mod items;
mod license_card;
mod nav_row;
mod search_row;
mod state;
mod view_strip;

use std::collections::HashMap;

use gpui::{AnyElement, AnyView, Context, IntoElement, Render, Subscription, Window, div, prelude::*, px};

use self::items::{NavItem, Target, nav_items};
pub use items::SidebarItem;
pub use nav_row::{BadgeStyle, NavRow};
pub use state::{SidebarEvent, SidebarState, SidebarView};

use crate::{
    commands::RunCommand,
    shell::{DragsWindow as _, Location, Section, ShellContext, ShellSettings, badge, sidebar_view},
    theme::ActiveTheme as _,
};

pub fn init(_: &mut gpui::App) {}

pub struct Sidebar {
    context: ShellContext,
    views: HashMap<SidebarView, Option<AnyView>>,
    _changes: [Subscription; 2],
}

impl Sidebar {
    pub fn new(context: ShellContext, cx: &mut Context<Self>) -> Self {
        let changes = [
            cx.observe(&context.navigation, |_, _, cx| cx.notify()),
            cx.observe(&context.sidebar, |_, _, cx| cx.notify()),
        ];
        Self {
            context,
            views: HashMap::new(),
            _changes: changes,
        }
    }

    fn render_nav_item(&self, item: NavItem, cx: &Context<Self>) -> AnyElement {
        let id = item.label.clone();
        match item.target {
            Target::Run(command) => NavRow::new(id, item.icon, item.label, move |_, window, cx| {
                window.dispatch_action(Box::new(RunCommand(command)), cx)
            })
            .into_any_element(),
            Target::Section(section) => {
                let context = self.context.clone();
                let style = if section == Section::Inbox {
                    BadgeStyle::Accent
                } else {
                    BadgeStyle::Count
                };
                NavRow::new(id, item.icon, item.label, move |_, _, cx| {
                    context.open(Location::Section(section), cx)
                })
                .active(self.is_active(section, cx))
                .badge(badge(section, &self.context, cx), style)
                .into_any_element()
            }
        }
    }

    fn is_active(&self, section: Section, cx: &Context<Self>) -> bool {
        self.context.navigation.read(cx).is_at(section)
            || self.context.sidebar.read(cx).browsed() == Some(section)
    }

    fn render_navigation(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let settings = ShellSettings::get(cx);
        let visible = |item: SidebarItem| settings.sidebar_visible.contains(&item);
        let creates_note = visible(SidebarItem::NewNote);
        settings
            .sidebar_order
            .iter()
            .copied()
            .filter(|item| visible(*item))
            .flat_map(|item| match item {
                SidebarItem::NewNote => vec![self.render_create_row(true, cx).into_any_element()],
                SidebarItem::NewCanvas if creates_note => Vec::new(),
                SidebarItem::NewCanvas => vec![self.render_create_row(false, cx).into_any_element()],
                SidebarItem::Agent if !settings.ai_enabled => Vec::new(),
                SidebarItem::Archive if !settings.archive_enabled => Vec::new(),
                SidebarItem::Search => vec![self.render_search_row(cx).into_any_element()],
                item => nav_items(item, settings.periods)
                    .into_iter()
                    .map(|item| self.render_nav_item(item, cx))
                    .collect(),
            })
            .collect()
    }
}

impl Render for Sidebar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let navigation = self.render_navigation(cx);
        let strip = self.render_view_strip(window, cx).into_any_element();
        let active = self.context.sidebar.read(cx).view();
        let context = self.context.clone();
        let view = self
            .views
            .entry(active)
            .or_insert_with(|| sidebar_view(active, &context, window, cx))
            .clone();
        let license = self.render_license(cx);
        let theme = cx.theme();
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(
                div()
                    .id("sidebar-header")
                    .drags_window()
                    .flex_none()
                    .w_full()
                    .h(theme.scale.px(48.) - px(6.)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap(px(2.))
                    .pt(px(10.))
                    .pb(px(2.))
                    .px(px(8.))
                    .children(navigation),
            )
            .child(strip)
            .child(div().flex().flex_col().flex_1().min_h_0().overflow_hidden().children(view))
            .children(license)
    }
}

mod browse;
mod counts;
mod create_row;
mod edge_fade;
mod empty_state;
mod file_lists;
mod file_tree;
mod frame;
mod items;
mod license_card;
mod list_row;
mod nav_row;
mod pane;
mod search_row;
mod state;
mod tags_pane;
mod view_strip;

#[cfg(test)]
mod tests;

use std::collections::HashMap;

use glyph_core::folio::FolioScope;
use gpui::{
    AnimationExt as _, AnyElement, AnyView, App, Context, Entity, IntoElement, Render,
    ScrollHandle, Subscription, Window, div, prelude::*, px,
};

pub use empty_state::SidebarEmptyState;
pub use file_tree::{DraggedEntry, extension_badge, sort_choices, sort_label, sort_menu};
pub(crate) use frame::sidebar_without_space;
pub use items::SidebarItem;
pub use nav_row::{BadgeStyle, NavRow};
pub use state::{SidebarEvent, SidebarState, SidebarView};

use self::{
    counts::NoteCounts,
    edge_fade::bottom_fade,
    file_lists::{PinnedPane, RecentsPane},
    frame::sidebar_frame,
    items::{NavItem, Target, nav_items},
    tags_pane::TagsPane,
    view_strip::ViewTab,
};
use crate::{
    commands::RunCommand,
    shell::{
        Location, Section, ShellContext, ShellSettings, register_sidebar_view, sidebar_calendar,
        sidebar_view,
    },
    theme::motion::{Curve, PANE_SLIDE},
    ui::{RevealsFocus as _, follows_focus},
};

pub fn init(cx: &mut App) {
    file_tree::init(cx);
    register_sidebar_view(SidebarView::Pinned, cx, |context, _, cx| {
        let context = context.clone();
        cx.new(|cx| PinnedPane::new(context, cx))
    });
    register_sidebar_view(SidebarView::Recents, cx, |context, _, cx| {
        let context = context.clone();
        cx.new(|cx| RecentsPane::new(context, cx))
    });
    register_sidebar_view(SidebarView::Tags, cx, |context, _, cx| {
        let context = context.clone();
        cx.new(|cx| TagsPane::new(context, cx))
    });
}

const SLIDE_OFFSET: f32 = 12.;
const LEAST_VIEW: f32 = 160.;
const VIEW_CHILD: usize = 2;

pub struct Sidebar {
    context: ShellContext,
    views: HashMap<SidebarView, Option<AnyView>>,
    shown: ViewTab,
    slide: Slide,
    calendar: Option<Option<AnyView>>,
    counts: Entity<NoteCounts>,
    scroll: ScrollHandle,
    _changes: [Subscription; 4],
}

#[derive(Clone, Copy, Default)]
struct Slide {
    turn: usize,
    from: f32,
}

impl Sidebar {
    fn calendar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyView> {
        let context = self.context.clone();
        self.calendar
            .get_or_insert_with(|| sidebar_calendar(&context, window, cx))
            .clone()
    }

    pub fn new(context: ShellContext, cx: &mut Context<Self>) -> Self {
        let counts = cx.new(|cx| NoteCounts::new(&context, cx));
        let changes = [
            cx.observe(&counts, |_, _, cx| cx.notify()),
            cx.observe(&context.navigation, |_, _, cx| cx.notify()),
            cx.observe(&context.sidebar, |_, _, cx| cx.notify()),
            cx.subscribe(&context.sidebar, |sidebar, _, event, cx| {
                if matches!(event, SidebarEvent::Reveal(_)) {
                    sidebar.scroll.scroll_to_item(VIEW_CHILD);
                    cx.notify();
                }
            }),
        ];
        Self {
            context,
            views: HashMap::new(),
            shown: ViewTab {
                view: SidebarView::default(),
                folder: None,
            },
            slide: Slide::default(),
            calendar: None,
            counts,
            scroll: ScrollHandle::new(),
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
                NavRow::new(id, item.icon, item.label, move |_, _, cx| {
                    context.open_section(section, cx)
                })
                .active(self.is_active(section, cx))
                .badge(self.counts.read(cx).label(section), badge_style(section))
                .into_any_element()
            }
        }
    }

    fn is_active(&self, section: Section, cx: &Context<Self>) -> bool {
        let navigation = self.context.navigation.read(cx);
        if navigation.is_at(section) && section != Section::AllNotes {
            return true;
        }
        let is_elsewhere = matches!(
            navigation.current(),
            Some(Location::Section(open)) if open != Section::AllNotes
        );
        let is_browsed = !is_elsewhere && self.context.sidebar.read(cx).browsed() == Some(section);
        let scope = self.context.shown_scope(cx);
        match section {
            Section::AllNotes => !is_elsewhere && scope == Some(&FolioScope::All),
            Section::Inbox => {
                let default = &self.context.settings(cx).note_creation.default_folder;
                let shown = scope.and_then(FolioScope::folder);
                is_browsed || shown.is_some_and(|shown| default.as_deref() == Some(shown.as_str()))
            }
            _ => is_browsed,
        }
    }

    fn follow_tab(&mut self, cx: &App) {
        let tab = self.tab(cx);
        if tab == self.shown {
            return;
        }
        let forward = self.tab_order(&tab, cx) > self.tab_order(&self.shown, cx);
        self.slide = Slide {
            turn: self.slide.turn + 1,
            from: if forward { SLIDE_OFFSET } else { -SLIDE_OFFSET },
        };
        self.shown = tab;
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
                SidebarItem::NewCanvas => {
                    vec![self.render_create_row(false, cx).into_any_element()]
                }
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
        self.follow_tab(cx);
        let slide = self.slide;
        let navigation = self.render_navigation(cx);
        let strip = self.render_view_strip(window, cx).into_any_element();
        let active = self.context.sidebar.read(cx).view();
        let context = self.context.clone();
        let view = self
            .views
            .entry(active)
            .or_insert_with(|| sidebar_view(active, &context, window, cx))
            .clone();
        let shows_calendar = ShellSettings::get(cx)
            .sidebar_visible
            .contains(&SidebarItem::Calendar);
        let calendar = shows_calendar.then(|| self.calendar(window, cx)).flatten();
        let content = div()
            .id("sidebar-content")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap(px(2.))
                    .pt(px(10.))
                    .pb(px(2.))
                    .px(px(8.))
                    .children(navigation.into_iter().enumerate().map(|(index, item)| {
                        div()
                            .child(item)
                            .reveals_focus(("sidebar-nav", index), window, cx)
                    })),
            )
            .child(
                div()
                    .flex_none()
                    .child(strip)
                    .reveals_focus("sidebar-strip", window, cx),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(LEAST_VIEW))
                    .overflow_hidden()
                    .child(
                        div()
                            .relative()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .children(view)
                            .with_animation(
                                ("sidebar-pane", slide.turn),
                                Curve::OutQuint.animation(PANE_SLIDE),
                                move |pane, progress| {
                                    if slide.turn == 0 {
                                        return pane;
                                    }
                                    pane.opacity(progress)
                                        .left(px(slide.from * (1. - progress)))
                                },
                            ),
                    )
                    .children(bottom_fade(cx)),
            )
            .children(calendar)
            .child(follows_focus(&self.scroll));
        let is_cut = self.scroll.max_offset().y > px(0.);
        let body = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(content)
            .children(is_cut.then(|| bottom_fade(cx)).flatten());
        sidebar_frame(body, cx)
    }
}

fn badge_style(section: Section) -> BadgeStyle {
    match section {
        Section::Inbox => BadgeStyle::Accent,
        _ => BadgeStyle::Count,
    }
}
